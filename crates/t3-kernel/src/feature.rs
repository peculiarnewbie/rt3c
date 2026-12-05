use crate::state::View;

/// Where a feature draws. The shell lays regions out; a feature fills one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Region {
    /// Left column: projects and threads.
    Sidebar,
    /// Bar above the timeline: thread title, branch, actions.
    ChatHeader,
    /// The scrolling conversation.
    Timeline,
    /// The prompt box under the timeline.
    Composer,
    /// Optional right column: diff, files, preview.
    RightPanel,
    /// Floats over the chat canvas: the area under the chat header that holds the timeline and
    /// the composer (upstream `ChatCanvas`). The shell lays it over that area with nothing in
    /// flow, so a feature pins itself (`El::pin`) inside it, as upstream's thread details card
    /// sits `absolute` at the canvas's top right. Its size is [`crate::canvas::CANVAS_KEY`]'s.
    ChatOverlay,
    /// Drawn over everything when open (dialogs, palette). Return `None` from `view` when closed.
    Overlay,
    /// A page in Settings, listed in the settings sidebar under `title`.
    SettingsPage { title: &'static str },
}

/// One screen-sized piece of the app. Each lives in its own crate under `features/`.
#[derive(Clone, Copy)]
pub struct Feature {
    /// Kebab-case id, equal to the crate folder name.
    pub id: &'static str,
    pub region: Region,
    /// Lower draws first inside a region.
    pub order: i32,
    pub view: fn(&crate::AppState, &mut rune::Cx<crate::AppState>) -> Option<View>,
}

static REGISTRY: std::sync::OnceLock<Vec<Feature>> = std::sync::OnceLock::new();

/// Every feature the app was built with, sorted by `order`. Set once by the app at startup; lets a
/// feature like the settings shell list the `Region::SettingsPage` features without depending on them.
pub fn registry() -> &'static [Feature] {
    REGISTRY.get().map(Vec::as_slice).unwrap_or(&[])
}

/// Called once by `apps/desktop`. Later calls are ignored.
pub fn install_registry(mut features: Vec<Feature>) {
    features.sort_by_key(|f| f.order);
    let _ = REGISTRY.set(features);
}
