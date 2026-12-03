//! Icons the home screen draws: lucide, as upstream imports them from `lucide-react`.
// TODO(t3-ui): an icon set in crates/t3-ui; until then each feature carries its own, as
// features/chat-header and features/sidebar do.

use rune::Icon;

/// Lucide `plus`: "Add project".
pub static PLUS: Icon = Icon {
    name: "no-active-thread-plus",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14"/><path d="M12 5v14"/></g>"#,
};

/// Lucide `message-square-dashed`: "Start without a project".
pub static MESSAGE_SQUARE_DASHED: Icon = Icon {
    name: "no-active-thread-message-square-dashed",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 3h2"/><path d="M16 19h-2"/><path d="M2 12v-2"/><path d="M2 16v5.286a.71.71 0 0 0 1.212.502l1.149-1.149"/><path d="M20 19a2 2 0 0 0 2-2v-1"/><path d="M22 10v2"/><path d="M22 6V5a2 2 0 0 0-2-2"/><path d="M4 3a2 2 0 0 0-2 2v1"/><path d="M8 19h2"/><path d="M8 3h2"/></g>"#,
};
