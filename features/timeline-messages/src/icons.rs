//! Work-log marks missing from `t3_ui::icons`. Upstream: the lucide icons `TimelineToolActivityIcon.tsx`
//! imports, plus its own `BrowserAppIcon` and `T3Wordmark` (`T3Wordmark.tsx`), at `UPSTREAM`.
//!
//! A mark that already lives in `t3_ui::icons` is used from there; this file holds only the ones
//! the shared set does not have yet, so they can move to `t3-ui` when another feature needs them.

use rune::Icon;
use t3_kernel::WorkIcon;
use t3_ui::icons as shared;

/// Lucide `brain`: reasoning, and the live thought line.
pub static BRAIN: Icon = Icon {
    name: "brain",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 18V5"/><path d="M15 13a4.17 4.17 0 0 1-3-4 4.17 4.17 0 0 1-3 4"/><path d="M17.598 6.5A3 3 0 1 0 12 5a3 3 0 1 0-5.598 1.5"/><path d="M17.997 5.125a4 4 0 0 1 2.526 5.77"/><path d="M18 18a4 4 0 0 0 2-7.464"/><path d="M19.967 17.483A4 4 0 1 1 12 18a4 4 0 1 1-7.967-.517"/><path d="M6 18a4 4 0 0 1-2-7.464"/><path d="M6.003 5.125a4 4 0 0 0-2.526 5.77"/></g>"#,
};

/// Lucide `check`: tone `info` entries.
pub static CHECK: Icon = Icon {
    name: "check",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 6 9 17l-5-5"/></g>"#,
};

/// Lucide `list-todo`: a todo-list entry.
pub static LIST_TODO: Icon = Icon {
    name: "list-todo",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M13 5h8"/><path d="M13 12h8"/><path d="M13 19h8"/><path d="m3 17 2 2 4-4"/><rect x="3" y="4" width="6" height="6" rx="1"/></g>"#,
};

/// Lucide `code-xml` (upstream `Code2Icon`): a JavaScript REPL tool call.
pub static CODE: Icon = Icon {
    name: "code-xml",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m18 16 4-4-4-4"/><path d="m6 8-4 4 4 4"/><path d="m14.5 4-5 16"/></g>"#,
};

/// Lucide `eye`: a read.
pub static EYE: Icon = Icon {
    name: "eye",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.062 12.348a1 1 0 0 1 0-.696 10.75 10.75 0 0 1 19.876 0 1 1 0 0 1 0 .696 10.75 10.75 0 0 1-19.876 0"/><circle cx="12" cy="12" r="3"/></g>"#,
};

/// Lucide `hammer`: the fallback for a mixed group and a dynamic tool.
pub static HAMMER: Icon = Icon {
    name: "hammer",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m15 12-9.373 9.373a1 1 0 0 1-3.001-3L12 9"/><path d="m18 15 4-4"/><path d="m21.5 11.5-1.914-1.914A2 2 0 0 1 19 8.172v-.344a2 2 0 0 0-.586-1.414l-1.657-1.657A6 6 0 0 0 12.516 3H9l1.243 1.243A6 6 0 0 1 12 8.485V10l2 2h1.172a2 2 0 0 1 1.414.586L18.5 14.5"/></g>"#,
};

/// Lucide `message-circle`: an approval or a question.
pub static MESSAGE_CIRCLE: Icon = Icon {
    name: "message-circle",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M2.992 16.342a2 2 0 0 1 .094 1.167l-1.065 3.29a1 1 0 0 0 1.236 1.168l3.413-.998a2 2 0 0 1 1.099.092 10 10 0 1 0-4.777-4.719"/></g>"#,
};

/// Lucide `shield`: the approval row's "Waiting for approval" mark.
pub static SHIELD: Icon = Icon {
    name: "shield",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/></g>"#,
};

/// Lucide `triangle-alert`: a warned approval option.
pub static TRIANGLE_ALERT: Icon = Icon {
    name: "triangle-alert",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m21.73 18-8-14a2 2 0 0 0-3.48 0l-8 14A2 2 0 0 0 4 21h16a2 2 0 0 0 1.73-3"/><path d="M12 9v4"/><path d="M12 17h.01"/></g>"#,
};

/// Lucide `terminal`: a command.
pub static TERMINAL: Icon = Icon {
    name: "terminal",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 19h8"/><path d="m4 17 6-6-6-6"/></g>"#,
};

/// Lucide `zap`: tone `tool` entries and a background task.
pub static ZAP: Icon = Icon {
    name: "zap",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 14a1 1 0 0 1-.78-1.63l9.9-10.2a.5.5 0 0 1 .86.46l-1.92 6.02A1 1 0 0 0 13 10h7a1 1 0 0 1 .78 1.63l-9.9 10.2a.5.5 0 0 1-.86-.46l1.92-6.02A1 1 0 0 0 11 14z"/></g>"#,
};

/// Lucide `chevron-right`: an expandable work entry.
pub static CHEVRON_RIGHT: Icon = Icon {
    name: "chevron-right",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m9 18 6-6-6-6"/></g>"#,
};

/// Lucide `chevron-down`: the same entry while open (upstream `rotate-90`).
pub static CHEVRON_DOWN: Icon = Icon {
    name: "chevron-down",
    view: 24.0,
    body: r#"<g fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m6 9 6 6 6-6"/></g>"#,
};

/// `BrowserAppIcon` in `TimelineToolActivityIcon.tsx`: a window with a cursor.
pub static BROWSER: Icon = Icon::svg(
    "browser",
    r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 19H7.2C4.4 19 3 17.5 3 14.6V7.4C3 4.5 4.5 3 7.4 3h8.2C18.5 3 20 4.5 20 7.4v2.4"/><circle cx="7.4" cy="7.2" r="0.75" fill="currentColor" stroke="none"/><path d="M11.2 7.2h4.3"/><path d="m12.4 11.4 7.5 2.6-3.4 1.6-1.5 3.6z" fill="currentColor" stroke="none"/></svg>"#,
);

/// `T3Wordmark` (`T3Wordmark.tsx`): a thread the agent created.
pub static T3_WORDMARK: Icon = Icon::svg(
    "t3-wordmark",
    r#"<svg viewBox="15.5309 37 94.3941 56.96"><path d="M33.4509 93V47.56H15.5309V37H64.3309V47.56H46.4109V93H33.4509ZM86.7253 93.96C82.832 93.96 78.9653 93.4533 75.1253 92.44C71.2853 91.3733 68.032 89.88 65.3653 87.96L70.4053 78.04C72.5386 79.5867 75.0186 80.8133 77.8453 81.72C80.672 82.6267 83.5253 83.08 86.4053 83.08C89.6586 83.08 92.2186 82.44 94.0853 81.16C95.952 79.88 96.8853 78.12 96.8853 75.88C96.8853 73.7467 96.0586 72.0667 94.4053 70.84C92.752 69.6133 90.0853 69 86.4053 69H80.4853V60.44L96.0853 42.76L97.5253 47.4H68.1653V37H107.365V45.4L91.8453 63.08L85.2853 59.32H89.0453C95.9253 59.32 101.125 60.8667 104.645 63.96C108.165 67.0533 109.925 71.0267 109.925 75.88C109.925 79.0267 109.099 81.9867 107.445 84.76C105.792 87.48 103.259 89.6933 99.8453 91.4C96.432 93.1067 92.0586 93.96 86.7253 93.96Z" fill="currentColor"/></svg>"#,
);

/// Upstream `WorkEntryIcon`: the mark a work row draws for a [`WorkIcon`]. The kernel names the
/// lucide icon ([`WorkIcon::lucide`]); shared marks come from `t3_ui::icons`, the rest live above.
pub(crate) fn work_icon(icon: WorkIcon) -> &'static Icon {
    match icon.lucide() {
        "bot" => &shared::BOT,
        "brain" => &BRAIN,
        "app-window" => &BROWSER,
        "check" => &CHECK,
        "list-todo" => &LIST_TODO,
        "circle-alert" => &shared::CIRCLE_ALERT,
        "code-xml" => &CODE,
        "smartphone" => &shared::SMARTPHONE,
        "eye" => &EYE,
        "globe" => &shared::GLOBE,
        "hammer" => &HAMMER,
        "message-circle" => &MESSAGE_CIRCLE,
        "search" => &shared::SEARCH,
        "square-pen" => &shared::SQUARE_PEN,
        "terminal" => &TERMINAL,
        "git-pull-request" => &shared::PULL_REQUEST,
        "t3-code" => &T3_WORDMARK,
        "wrench" => &shared::WRENCH,
        "x" => &shared::X,
        "zap" => &ZAP,
        _ => &HAMMER,
    }
}
