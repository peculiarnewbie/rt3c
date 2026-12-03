//! SVG bodies for the marks the sidebar chrome draws. Upstream:
//! `apps/web/src/components/T3Wordmark.tsx` (the wordmark path) and the lucide icons
//! `search`, `square-pen`, `folder`, `x`, `settings`, `git-pull-request-arrow`, `circle-dot`
//! and `chart-no-axes-column`, as used by
//! `apps/web/src/components/sidebar/SidebarChrome.tsx`,
//! `apps/web/src/components/sidebar/SidebarThreadHeader.tsx`,
//! `apps/web/src/components/pullRequest/pullRequestIcons.tsx` and
//! `apps/web/src/components/issue/issuePresentation.tsx` at `UPSTREAM`.
//!
//! `Icon::svg` takes a root `<svg viewBox=..>` for a non-square mark (the wordmark); the lucide
//! marks use the 24-unit body form and inherit the element's colour.

use rune::Icon;

/// The T3 wordmark: upstream's `T3Wordmark` path, drawn at its natural 94.39 × 56.96 ratio.
pub const WORDMARK: Icon = Icon::svg(
    "sidebar-chrome-wordmark",
    r#"<svg viewBox="15.5309 37 94.3941 56.96" xmlns="http://www.w3.org/2000/svg"><path d="M33.4509 93V47.56H15.5309V37H64.3309V47.56H46.4109V93H33.4509ZM86.7253 93.96C82.832 93.96 78.9653 93.4533 75.1253 92.44C71.2853 91.3733 68.032 89.88 65.3653 87.96L70.4053 78.04C72.5386 79.5867 75.0186 80.8133 77.8453 81.72C80.672 82.6267 83.5253 83.08 86.4053 83.08C89.6586 83.08 92.2186 82.44 94.0853 81.16C95.952 79.88 96.8853 78.12 96.8853 75.88C96.8853 73.7467 96.0586 72.0667 94.4053 70.84C92.752 69.6133 90.0853 69 86.4053 69H80.4853V60.44L96.0853 42.76L97.5253 47.4H68.1653V37H107.365V45.4L91.8453 63.08L85.2853 59.32H89.0453C95.9253 59.32 101.125 60.8667 104.645 63.96C108.165 67.0533 109.925 71.0267 109.925 75.88C109.925 79.0267 109.099 81.9867 107.445 84.76C105.792 87.48 103.259 89.6933 99.8453 91.4C96.432 93.1067 92.0586 93.96 86.7253 93.96Z" fill="currentColor"/></svg>"#,
);

pub const SEARCH: Icon = Icon {
    name: "sidebar-chrome-search",
    view: 24.0,
    body: r#"<path d="m21 21-4.34-4.34" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><circle cx="11" cy="11" r="8" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub const SQUARE_PEN: Icon = Icon {
    name: "sidebar-chrome-square-pen",
    view: 24.0,
    body: r#"<path d="M12 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2v-7" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M18.375 2.625a1 1 0 0 1 3 3l-9.013 9.014a2 2 0 0 1-.853.505l-2.873.84a.5.5 0 0 1-.62-.62l.84-2.873a2 2 0 0 1 .506-.852z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub const FOLDER: Icon = Icon {
    name: "sidebar-chrome-folder",
    view: 24.0,
    body: r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub const X: Icon = Icon {
    name: "sidebar-chrome-x",
    view: 24.0,
    body: r#"<path d="M18 6 6 18" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="m6 6 12 12" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub const SETTINGS: Icon = Icon {
    name: "sidebar-chrome-settings",
    view: 24.0,
    body: r#"<path d="M9.671 4.136a2.34 2.34 0 0 1 4.659 0 2.34 2.34 0 0 0 3.319 1.915 2.34 2.34 0 0 1 2.33 4.033 2.34 2.34 0 0 0 0 3.831 2.34 2.34 0 0 1-2.33 4.033 2.34 2.34 0 0 0-3.319 1.915 2.34 2.34 0 0 1-4.659 0 2.34 2.34 0 0 0-3.32-1.915 2.34 2.34 0 0 1-2.33-4.033 2.34 2.34 0 0 0 0-3.831A2.34 2.34 0 0 1 6.35 6.051a2.34 2.34 0 0 0 3.319-1.915" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><circle cx="12" cy="12" r="3" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub const PULL_REQUEST: Icon = Icon {
    name: "sidebar-chrome-git-pull-request-arrow",
    view: 24.0,
    body: r#"<circle cx="5" cy="6" r="3" stroke="currentColor" stroke-width="2" fill="none"/><path d="M5 9v12" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><circle cx="19" cy="18" r="3" stroke="currentColor" stroke-width="2" fill="none"/><path d="m15 9-3-3 3-3" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 6h5a2 2 0 0 1 2 2v7" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

pub const ISSUE: Icon = Icon {
    name: "sidebar-chrome-circle-dot",
    view: 24.0,
    body: r#"<circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2" fill="none"/><circle cx="12" cy="12" r="1" stroke="currentColor" stroke-width="2" fill="none"/>"#,
};

pub const USAGE: Icon = Icon {
    name: "sidebar-chrome-chart-no-axes-column",
    view: 24.0,
    body: r#"<path d="M5 21v-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M12 21V3" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/><path d="M19 21V9" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};
