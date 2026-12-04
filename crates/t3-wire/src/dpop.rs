//! RFC 9449 DPoP (Demonstrating Proof-of-Possession) ES256 proof generation (native + wasm32).
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/shared/src/dpop.ts` (`verifyDpopProof`, `computeDpopJwkThumbprint`,
//!   `computeDpopAccessTokenHash`)
//! - `packages/shared/src/dpopCommon.ts` (`DpopPublicJwk`, `normalizeDpopHtu`)
//! - `apps/server/src/auth/dpop.ts` (`checkRequestDpopProof`)

use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::SessionError;

const DPOP_TYP: &str = "dpop+jwt";
const DPOP_ALG: &str = "ES256";

/// Public P-256 JWK embedded in a DPoP proof header (`packages/shared/src/dpopCommon.ts`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DpopPublicJwk {
    pub kty: String,
    pub crv: String,
    pub x: String,
    pub y: String,
}

/// P-256 ES256 keypair used to bind OAuth access tokens and WebSocket tickets via DPoP.
#[derive(Clone)]
pub struct DpopKeyPair {
    signing: SigningKey,
}

impl fmt::Debug for DpopKeyPair {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DpopKeyPair")
            .field("thumbprint", &self.thumbprint())
            .finish()
    }
}

impl PartialEq for DpopKeyPair {
    fn eq(&self, other: &Self) -> bool {
        self.to_secret_bytes() == other.to_secret_bytes()
    }
}

impl Eq for DpopKeyPair {}

impl DpopKeyPair {
    /// Generates a fresh random P-256 keypair using OS/browser CSPRNG (`getrandom`).
    pub fn generate() -> Result<Self, SessionError> {
        loop {
            let mut bytes = [0u8; 32];
            getrandom::getrandom(&mut bytes)
                .map_err(|e| SessionError::Transport(format!("CSPRNG failed: {e}")))?;
            if let Ok(signing) = SigningKey::from_slice(&bytes) {
                return Ok(Self { signing });
            }
        }
    }

    /// Restores a keypair from its 32-byte raw P-256 private scalar.
    pub fn from_secret_bytes(bytes: &[u8; 32]) -> Result<Self, SessionError> {
        let signing = SigningKey::from_slice(bytes)
            .map_err(|e| SessionError::Protocol(format!("invalid P-256 secret key: {e}")))?;
        Ok(Self { signing })
    }

    /// Exports the 32-byte raw P-256 private scalar for secure persistence.
    pub fn to_secret_bytes(&self) -> [u8; 32] {
        let mut out = [0u8; 32];
        out.copy_from_slice(&self.signing.to_bytes());
        out
    }

    /// Returns the public JWK (`kty: "EC"`, `crv: "P-256"`, base64url `x` and `y`).
    pub fn public_jwk(&self) -> DpopPublicJwk {
        let verifying: VerifyingKey = *self.signing.verifying_key();
        let point = verifying.to_encoded_point(false);
        let x = URL_SAFE_NO_PAD.encode(point.x().expect("uncompressed P-256 point has x"));
        let y = URL_SAFE_NO_PAD.encode(point.y().expect("uncompressed P-256 point has y"));
        DpopPublicJwk {
            kty: "EC".to_owned(),
            crv: "P-256".to_owned(),
            x,
            y,
        }
    }

    /// RFC 7638 JWK thumbprint matching upstream `computeDpopJwkThumbprint`.
    pub fn thumbprint(&self) -> String {
        compute_jwk_thumbprint(&self.public_jwk())
    }

    /// Signs a compact ES256 `dpop+jwt` proof for `method` and `url` (and optional `access_token`
    /// or `wsTicket` bound via `ath`).
    pub fn sign_proof(
        &self,
        method: &str,
        url: &str,
        access_token: Option<&str>,
    ) -> Result<String, SessionError> {
        let iat = now_epoch_seconds();
        let jti = fresh_jti()?;
        self.sign_proof_at(method, url, access_token, iat, &jti)
    }

    /// Signs a DPoP proof with explicit `iat` and `jti` (useful for deterministic tests).
    pub fn sign_proof_at(
        &self,
        method: &str,
        url: &str,
        access_token: Option<&str>,
        iat: i64,
        jti: &str,
    ) -> Result<String, SessionError> {
        let htu = normalize_dpop_htu(url)?;
        let header = serde_json::json!({
            "typ": DPOP_TYP,
            "alg": DPOP_ALG,
            "jwk": self.public_jwk(),
        });
        let mut payload = serde_json::json!({
            "htm": method.to_ascii_uppercase(),
            "htu": htu,
            "jti": jti,
            "iat": iat,
        });
        if let Some(tok) = access_token {
            payload["ath"] = serde_json::Value::String(compute_access_token_hash(tok));
        }

        let header_b64 = URL_SAFE_NO_PAD.encode(
            serde_json::to_vec(&header).map_err(|e| SessionError::Serialize(e.to_string()))?,
        );
        let payload_b64 = URL_SAFE_NO_PAD.encode(
            serde_json::to_vec(&payload).map_err(|e| SessionError::Serialize(e.to_string()))?,
        );
        let signing_input = format!("{header_b64}.{payload_b64}");

        // p256's Signer hashes with SHA-256 and produces IEEE P1363 compact 64-byte (r || s).
        let sig: Signature = self.signing.sign(signing_input.as_bytes());
        let sig_b64 = URL_SAFE_NO_PAD.encode(sig.to_bytes());
        Ok(format!("{signing_input}.{sig_b64}"))
    }
}

/// Computes the RFC 7638 JWK thumbprint (`base64url(sha256(canonical_json))`).
pub fn compute_jwk_thumbprint(jwk: &DpopPublicJwk) -> String {
    // Keys MUST be in lexicographical order: crv, kty, x, y.
    let canonical = format!(
        r#"{{"crv":"{}","kty":"{}","x":"{}","y":"{}"}}"#,
        jwk.crv, jwk.kty, jwk.x, jwk.y
    );
    let digest = Sha256::digest(canonical.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// Computes the DPoP `ath` claim (`base64url(sha256(access_token))`).
pub fn compute_access_token_hash(access_token: &str) -> String {
    let digest = Sha256::digest(access_token.as_bytes());
    URL_SAFE_NO_PAD.encode(digest)
}

/// Normalizes a request URL to its RFC 9449 `htu` form (HTTP(S) scheme, no query or fragment),
/// matching upstream `normalizeDpopHtu`.
pub fn normalize_dpop_htu(url: &str) -> Result<String, SessionError> {
    let trimmed = url.trim();
    let http_url = if let Some(rest) = trimmed.strip_prefix("ws://") {
        format!("http://{rest}")
    } else if let Some(rest) = trimmed.strip_prefix("wss://") {
        format!("https://{rest}")
    } else if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        trimmed.to_owned()
    } else {
        return Err(SessionError::InvalidUrl(format!(
            "DPoP htu requires http(s) or ws(s) URL, got {url:?}"
        )));
    };
    let no_frag = http_url.split('#').next().unwrap_or(&http_url);
    let no_query = no_frag.split('?').next().unwrap_or(no_frag);
    Ok(no_query.to_owned())
}

fn fresh_jti() -> Result<String, SessionError> {
    let mut bytes = [0u8; 16];
    getrandom::getrandom(&mut bytes)
        .map_err(|e| SessionError::Transport(format!("CSPRNG failed: {e}")))?;
    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

#[cfg(not(target_arch = "wasm32"))]
fn now_epoch_seconds() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[cfg(target_arch = "wasm32")]
fn now_epoch_seconds() -> i64 {
    (js_sys::Date::now() / 1000.0) as i64
}

#[cfg(test)]
mod tests {
    use p256::ecdsa::signature::Verifier;

    use super::*;

    #[test]
    fn normalizes_htu_stripping_query_fragment_and_ws_scheme() {
        assert_eq!(
            normalize_dpop_htu("wss://host.example/ws?wsTicket=abc#frag").unwrap(),
            "https://host.example/ws"
        );
        assert_eq!(
            normalize_dpop_htu("http://127.0.0.1:3773/oauth/token?foo=1").unwrap(),
            "http://127.0.0.1:3773/oauth/token"
        );
    }

    #[test]
    fn signs_verifiable_es256_dpop_proof_with_ath_and_thumbprint() {
        let key = DpopKeyPair::generate().unwrap();
        let restored = DpopKeyPair::from_secret_bytes(&key.to_secret_bytes()).unwrap();
        assert_eq!(key.thumbprint(), restored.thumbprint());

        let proof = key
            .sign_proof_at(
                "post",
                "http://127.0.0.1:3773/api/auth/websocket-ticket/rpc?ignored=1",
                Some("my-access-token"),
                1_700_000_000,
                "jti-123",
            )
            .unwrap();

        let parts: Vec<&str> = proof.split('.').collect();
        assert_eq!(parts.len(), 3);

        let header: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[0]).unwrap()).unwrap();
        assert_eq!(header["typ"], "dpop+jwt");
        assert_eq!(header["alg"], "ES256");
        assert_eq!(header["jwk"]["kty"], "EC");
        assert_eq!(header["jwk"]["crv"], "P-256");
        assert!(header["jwk"].get("d").is_none());

        let payload: serde_json::Value =
            serde_json::from_slice(&URL_SAFE_NO_PAD.decode(parts[1]).unwrap()).unwrap();
        assert_eq!(payload["htm"], "POST");
        assert_eq!(
            payload["htu"],
            "http://127.0.0.1:3773/api/auth/websocket-ticket/rpc"
        );
        assert_eq!(payload["jti"], "jti-123");
        assert_eq!(payload["iat"], 1_700_000_000);
        assert_eq!(
            payload["ath"],
            compute_access_token_hash("my-access-token")
        );

        let sig_bytes = URL_SAFE_NO_PAD.decode(parts[2]).unwrap();
        assert_eq!(sig_bytes.len(), 64);
        let sig = Signature::from_slice(&sig_bytes).unwrap();
        let signing_input = format!("{}.{}", parts[0], parts[1]);
        key.signing
            .verifying_key()
            .verify(signing_input.as_bytes(), &sig)
            .unwrap();
    }
}
