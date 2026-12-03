//! The few glyphs the diff panel needs, drawn from upstream's own sets: the file-state
//! symbols are `@pierre/diffs`'s `sprite` (the diff surface's file icons, drawn by
//! `apps/web/src/components/diffs/AnnotatableCodeView.tsx`'s CodeView), the controls are
//! lucide (the web app's icon set, as imported by `apps/web/src/components/DiffPanel.tsx`).

use rune::Icon;

/// Lucide `chevron-down`: the scope button's affordance.
pub static CHEVRON_DOWN: Icon = Icon {
    name: "diff-panel-chevron-down",
    view: 24.0,
    body: r#"<path d="m6 9 6 6 6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Lucide `chevron-right`: a collapsed file's affordance.
pub static CHEVRON_RIGHT: Icon = Icon {
    name: "diff-panel-chevron-right",
    view: 24.0,
    body: r#"<path d="m9 18 6-6-6-6" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Lucide `rows-3`: the stacked (unified) diff layout (`DiffPanel.tsx`'s `Rows3Icon`).
pub static ROWS_3: Icon = Icon {
    name: "diff-panel-rows-3",
    view: 24.0,
    body: r#"<rect width="18" height="18" x="3" y="3" rx="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M21 9H3M21 15H3" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

/// Lucide `columns-2`: the split diff layout (`Columns2Icon`).
pub static COLUMNS_2: Icon = Icon {
    name: "diff-panel-columns-2",
    view: 24.0,
    body: r#"<rect width="18" height="18" x="3" y="3" rx="2" stroke="currentColor" stroke-width="2" fill="none"/><path d="M12 3v18" stroke="currentColor" stroke-width="2" stroke-linecap="round"/>"#,
};

/// Lucide `text-wrap`: the line-wrapping toggle (`TextWrapIcon`).
pub static TEXT_WRAP: Icon = Icon {
    name: "diff-panel-text-wrap",
    view: 24.0,
    body: r#"<path d="m16 16-2 2 2 2M3 12h15a3 3 0 1 1 0 6h-4M3 18h7M3 6h18" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Lucide `chevrons-down-up`: collapse every file (`ChevronsDownUpIcon`).
pub static CHEVRONS_DOWN_UP: Icon = Icon {
    name: "diff-panel-chevrons-down-up",
    view: 24.0,
    body: r#"<path d="m7 20 5-5 5 5M7 4l5 5 5-5" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// Lucide `chevrons-up-down`: expand every file (`ChevronsUpDownIcon`).
pub static CHEVRONS_UP_DOWN: Icon = Icon {
    name: "diff-panel-chevrons-up-down",
    view: 24.0,
    body: r#"<path d="m7 15 5 5 5-5M7 9l5-5 5 5" stroke="currentColor" stroke-width="2" fill="none" stroke-linecap="round" stroke-linejoin="round"/>"#,
};

/// `@pierre/diffs` `diffs-icon-symbol-modified`: a file changed in place.
pub static SYMBOL_MODIFIED: Icon = Icon {
    name: "diff-panel-symbol-modified",
    view: 16.0,
    body: r#"<g fill="currentColor"><path d="M1.5 8c0 1.613.088 2.806.288 3.704.196.88.478 1.381.802 1.706s.826.607 1.706.802c.898.2 2.091.288 3.704.288s2.806-.088 3.704-.288c.88-.195 1.381-.478 1.706-.802s.607-.826.802-1.706c.2-.898.288-2.091.288-3.704s-.088-2.806-.288-3.704c-.195-.88-.478-1.381-.802-1.706s-.826-.606-1.706-.802C10.806 1.588 9.613 1.5 8 1.5s-2.806.088-3.704.288c-.88.196-1.381.478-1.706.802s-.606.826-.802 1.706C1.588 5.194 1.5 6.387 1.5 8M0 8c0-6.588 1.412-8 8-8s8 1.412 8 8-1.412 8-8 8-8-1.412-8-8m8 3a3 3 0 1 0 0-6 3 3 0 0 0 0 6"/></g>"#,
};

/// `@pierre/diffs` `diffs-icon-symbol-added`: a new file.
pub static SYMBOL_ADDED: Icon = Icon {
    name: "diff-panel-symbol-added",
    view: 16.0,
    body: r#"<g fill="currentColor"><path d="M8 4a.75.75 0 0 1 .75.75v2.5h2.5a.75.75 0 0 1 0 1.5h-2.5v2.5a.75.75 0 0 1-1.5 0v-2.5h-2.5a.75.75 0 0 1 0-1.5h2.5v-2.5A.75.75 0 0 1 8 4"/><path d="M1.788 4.296c.196-.88.478-1.381.802-1.706s.826-.606 1.706-.802C5.194 1.588 6.387 1.5 8 1.5s2.806.088 3.704.288c.88.196 1.381.478 1.706.802s.607.826.802 1.706c.2.898.288 2.091.288 3.704s-.088 2.806-.288 3.704c-.195.88-.478 1.381-.802 1.706s-.826.607-1.706.802c-.898.2-2.091.288-3.704.288s-2.806-.088-3.704-.288c-.88-.195-1.381-.478-1.706-.802s-.606-.826-.802-1.706C1.588 10.806 1.5 9.613 1.5 8s.088-2.806.288-3.704M8 0C1.412 0 0 1.412 0 8s1.412 8 8 8 8-1.412 8-8-1.412-8-8-8"/></g>"#,
};

/// `@pierre/diffs` `diffs-icon-symbol-deleted`: a removed file.
pub static SYMBOL_DELETED: Icon = Icon {
    name: "diff-panel-symbol-deleted",
    view: 16.0,
    body: r#"<g fill="currentColor"><path d="M4 8a.75.75 0 0 1 .75-.75h6.5a.75.75 0 0 1 0 1.5h-6.5A.75.75 0 0 1 4 8"/><path d="M1.788 4.296c.196-.88.478-1.381.802-1.706s.826-.606 1.706-.802C5.194 1.588 6.387 1.5 8 1.5s2.806.088 3.704.288c.88.196 1.381.478 1.706.802s.607.826.802 1.706c.2.898.288 2.091.288 3.704s-.088 2.806-.288 3.704c-.195.88-.478 1.381-.802 1.706s-.826.607-1.706.802c-.898.2-2.091.288-3.704.288s-2.806-.088-3.704-.288c-.88-.195-1.381-.478-1.706-.802s-.606-.826-.802-1.706C1.588 10.806 1.5 9.613 1.5 8s.088-2.806.288-3.704M8 0C1.412 0 0 1.412 0 8s1.412 8 8 8 8-1.412 8-8-1.412-8-8-8"/></g>"#,
};

/// `@pierre/diffs` `diffs-icon-symbol-moved`: a renamed file.
pub static SYMBOL_MOVED: Icon = Icon {
    name: "diff-panel-symbol-moved",
    view: 16.0,
    body: r#"<g fill="currentColor"><path d="M1.788 4.296c.196-.88.478-1.381.802-1.706s.826-.606 1.706-.802C5.194 1.588 6.387 1.5 8 1.5s2.806.088 3.704.288c.88.196 1.381.478 1.706.802s.607.826.802 1.706c.2.898.288 2.091.288 3.704s-.088 2.806-.288 3.704c-.195.88-.478 1.381-.802 1.706s-.826.607-1.706.802c-.898.2-2.091.288-3.704.288s-2.806-.088-3.704-.288c-.88-.195-1.381-.478-1.706-.802s-.606-.826-.802-1.706C1.588 10.806 1.5 9.613 1.5 8s.088-2.806.288-3.704M8 0C1.412 0 0 1.412 0 8s1.412 8 8 8 8-1.412 8-8-1.412-8-8-8"/><path d="M8.495 4.695a.75.75 0 0 0-.05 1.06L10.486 8l-2.041 2.246a.75.75 0 0 0 1.11 1.008l2.5-2.75a.75.75 0 0 0 0-1.008l-2.5-2.75a.75.75 0 0 0-1.06-.051m-4 0a.75.75 0 0 0-.05 1.06l2.044 2.248-1.796 1.995a.75.75 0 0 0 1.114 1.004l2.25-2.5a.75.75 0 0 0-.002-1.007l-2.5-2.75a.75.75 0 0 0-1.06-.05"/></g>"#,
};
