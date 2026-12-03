//! Icons the message markdown draws: lucide's `copy` and `wrap-text`, as
//! `apps/web/src/components/chat/MarkdownCodeBlock.tsx` imports them from `lucide-react` at
//! `UPSTREAM`.
// TODO(t3-ui): an icon set in crates/t3-ui; until then each feature carries its own, as
// features/sidebar and features/chat-header do.

use rune::Icon;

/// Lucide `copy`: the code block and table copy actions.
pub static COPY: Icon = Icon {
    name: "timeline-markdown-copy",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/></g>"#,
};

/// Lucide `wrap-text`: the code block's line-wrap toggle.
pub static WRAP_TEXT: Icon = Icon {
    name: "timeline-markdown-wrap-text",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="3" x2="21" y1="6" y2="6"/><path d="M3 12h15a3 3 0 1 1 0 6h-4"/><polyline points="16 16 14 18 16 20"/><line x1="3" x2="10" y1="18" y2="18"/></g>"#,
};
