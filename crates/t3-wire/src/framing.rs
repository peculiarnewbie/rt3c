//! Large WebSocket frame splitting and reassembly.
//!
//! Upstream: `packages/shared/src/socketFrameParts.ts` at `UPSTREAM`.
//!
//! When a client opts in with `?frameParts=1`, the server splits text frames larger than
//! `SOCKET_FRAME_PART_BYTES` into consecutive WebSocket messages. Every part except the last
//! starts with ASCII record separator (`\u{001e}`), which can never begin valid JSON. Holding
//! back intermediate parts still counts as socket liveness (matching upstream's synthetic
//! `{"_tag":"Pong"}`).

use std::borrow::Cow;

/// Query parameter that opts a WebSocket connection into server-side frame splitting.
pub const SOCKET_FRAME_PARTS_QUERY_PARAM: &str = "frameParts";

/// Maximum UTF-8 byte length per wire part (48 KiB), matching upstream's `SOCKET_FRAME_PART_BYTES`.
pub const SOCKET_FRAME_PART_BYTES: usize = 48 * 1024;

/// Leading marker on every part except the final one.
pub const PART_PREFIX: char = '\u{001e}';

/// Result of feeding one raw WebSocket text message into [`FrameJoiner`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinedFrame<'a> {
    /// An intermediate `\u{001e}`-prefixed part was buffered. Counts as liveness.
    PartReceived,
    /// A complete JSON frame is ready to decode.
    Complete(Cow<'a, str>),
}

/// Client-side reassembler for `\u{001e}`-prefixed frame parts (`joinSocketFrameParts`).
#[derive(Clone, Debug, Default)]
pub struct FrameJoiner {
    pending: String,
}

impl FrameJoiner {
    pub fn new() -> Self {
        Self {
            pending: String::new(),
        }
    }

    /// Feeds one WebSocket text message and returns either [`JoinedFrame::PartReceived`] or a
    /// complete JSON text frame.
    pub fn push<'a>(&mut self, frame: &'a str) -> JoinedFrame<'a> {
        if let Some(rest) = frame.strip_prefix(PART_PREFIX) {
            self.pending.push_str(rest);
            return JoinedFrame::PartReceived;
        }
        if self.pending.is_empty() {
            return JoinedFrame::Complete(Cow::Borrowed(frame));
        }
        self.pending.push_str(frame);
        let whole = std::mem::take(&mut self.pending);
        JoinedFrame::Complete(Cow::Owned(whole))
    }

    /// Clears any buffered incomplete frame parts (e.g. on disconnect).
    pub fn clear(&mut self) {
        self.pending.clear();
    }
}

/// Splits a UTF-8 frame into wire parts of at most `part_bytes` bytes, matching upstream's
/// `splitSocketFrame` (never splitting inside a UTF-8 scalar value).
pub fn split_socket_frame(frame: &str, part_bytes: usize) -> Vec<String> {
    if frame.len() <= part_bytes {
        return vec![frame.to_owned()];
    }
    let prefix_len = PART_PREFIX.len_utf8();
    let limit = part_bytes.max(prefix_len + 4);
    let mut parts = Vec::new();
    let mut start = 0;
    let mut bytes = prefix_len;
    for (idx, ch) in frame.char_indices() {
        let size = ch.len_utf8();
        if bytes + size > limit && idx > start {
            let mut part = String::with_capacity(prefix_len + (idx - start));
            part.push(PART_PREFIX);
            part.push_str(&frame[start..idx]);
            parts.push(part);
            start = idx;
            bytes = prefix_len;
        }
        bytes += size;
    }
    parts.push(frame[start..].to_owned());
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_frame_passes_through_without_splitting() {
        let raw = r#"{"_tag":"Pong"}"#;
        let parts = split_socket_frame(raw, SOCKET_FRAME_PART_BYTES);
        assert_eq!(parts, vec![raw]);

        let mut joiner = FrameJoiner::new();
        assert_eq!(joiner.push(raw), JoinedFrame::Complete(Cow::Borrowed(raw)));
    }

    #[test]
    fn multi_part_frame_reassembles_utf8_intact() {
        let payload = "hello 🚀 world — café ".repeat(20);
        let parts = split_socket_frame(&payload, 32);
        assert!(parts.len() > 2);
        for part in &parts[..parts.len() - 1] {
            assert!(part.starts_with(PART_PREFIX));
            assert!(part.len() <= 32);
        }
        assert!(!parts.last().unwrap().starts_with(PART_PREFIX));

        let mut joiner = FrameJoiner::new();
        for part in &parts[..parts.len() - 1] {
            assert_eq!(joiner.push(part), JoinedFrame::PartReceived);
        }
        assert_eq!(
            joiner.push(parts.last().unwrap()),
            JoinedFrame::Complete(Cow::Owned(payload.clone()))
        );

        // Next unsplit frame works cleanly without stale buffer.
        let next = r#"{"_tag":"Pong"}"#;
        assert_eq!(
            joiner.push(next),
            JoinedFrame::Complete(Cow::Borrowed(next))
        );
    }
}
