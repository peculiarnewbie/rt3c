//! Effect RPC frames (`effect/rpc/RpcMessage.ts`, the `*Encoded` types).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Effect accepts a string or a number; we always send decimal strings, as its client does.
pub type RequestId = String;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum FromClient {
    Request {
        id: RequestId,
        tag: String,
        payload: Value,
        headers: Vec<(String, String)>,
    },
    Ack {
        #[serde(rename = "requestId")]
        request_id: RequestId,
    },
    Interrupt {
        #[serde(rename = "requestId")]
        request_id: RequestId,
    },
    Ping,
    Eof,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum FromServer {
    /// Stream items for a streaming RPC. The client answers each with `Ack`.
    Chunk {
        #[serde(rename = "requestId", deserialize_with = "id_string")]
        request_id: RequestId,
        values: Vec<Value>,
    },
    Exit {
        #[serde(rename = "requestId", deserialize_with = "id_string")]
        request_id: RequestId,
        exit: Exit,
    },
    Defect {
        defect: Value,
    },
    Pong,
    ClientProtocolError {
        error: Value,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum Exit {
    Success { value: Value },
    Failure { cause: Vec<Cause> },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag")]
pub enum Cause {
    Fail {
        error: Value,
    },
    Die {
        defect: Value,
    },
    Interrupt {
        #[serde(rename = "fiberId", default)]
        fiber_id: Option<i64>,
    },
}

fn id_string<'de, D: serde::Deserializer<'de>>(d: D) -> Result<RequestId, D::Error> {
    Ok(match Value::deserialize(d)? {
        Value::String(s) => s,
        other => other.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn request_encodes_like_effect() {
        let frame = FromClient::Request {
            id: "1".into(),
            tag: "server.getConfig".into(),
            payload: serde_json::json!({}),
            headers: vec![],
        };
        assert_eq!(
            serde_json::to_string(&frame).unwrap(),
            r#"{"_tag":"Request","id":"1","tag":"server.getConfig","payload":{},"headers":[]}"#
        );
    }

    #[test]
    fn exit_with_numeric_id_decodes() {
        let raw = r#"{"_tag":"Exit","requestId":7,"exit":{"_tag":"Success","value":3}}"#;
        let FromServer::Exit { request_id, exit } = serde_json::from_str(raw).unwrap() else {
            panic!("not an exit")
        };
        assert_eq!(request_id, "7");
        assert_eq!(exit, Exit::Success { value: 3.into() });
    }
}
