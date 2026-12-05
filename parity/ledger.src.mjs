// Source for ledger.json. Edit here, then `node parity/ledger.src.mjs` rewrites ledger.json.
// Card statuses live in ledger.json and survive regeneration.
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join, dirname } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const W = "apps/web/src/components/";
const UI = W + "ui/";
const C = W + "chat/";
const S = W + "settings/";

// tier: "strong" = foundation work for a capable model; "swarm" = one feature folder, fixture-only.
// writes: the only paths the branch may change. reads: upstream files (at UPSTREAM) to port.
// `folder`: extend an existing feature instead of adding one (timeline rows all live in
// features/timeline-messages, since features can't call each other).
const feature = (id, title, region, reads, deps, accept, { extraDeps = [], folder = id, extraWrites = [] } = {}) => ({
  id: `F-${id}`, title, tier: "swarm", deps: [...deps, ...extraDeps], region,
  writes: [`features/${folder}/`, ...extraWrites], reads, accept,
});
const primitive = (id, title, reads, accept) => ({
  id: `UI-${id}`, title, tier: "swarm", deps: [],
  writes: [`crates/t3-ui/src/primitives/${id}.rs`], reads,
  accept: [...accept, "`story()` shows every variant, light and dark (`--scene ui-gallery` / `ui-gallery-light`)"],
});

const cards = [
  // ---- Foundation (strong) ----
  { id: "W-001", title: "Generate Rust types for every RPC from contract/contract.json", tier: "strong", deps: [],
    writes: ["crates/t3-wire/", "crates/t3-wire-codegen/", "contract/", "Cargo.lock"], reads: ["packages/contracts/src/rpc.ts"],
    accept: ["`node contract/export.ts` then `cargo run -p t3-wire --bin t3-wire-codegen` regenerates crates/t3-wire/src/generated/ with no diff", "a typed method per RPC: payload struct, success type, error enum, stream flag", "round-trips sample payloads captured from a live server"] },
  { id: "W-002", title: "WebSocket transport, auth ticket and Effect RPC session (native + wasm)", tier: "strong", deps: ["W-001"],
    writes: ["crates/t3-wire/"], reads: ["packages/client-runtime/src/rpc/session.ts", "packages/client-runtime/src/rpc/protocol.ts", "packages/shared/src/socketFrameParts.ts", "apps/server/src/ws.ts"],
    accept: ["connects to a local `t3 serve` with a session token, calls server.getConfig, gets a typed answer", "streams ack each chunk; ping/pong keeps the socket alive", "same API on wasm32 over web-sys WebSocket"] },
  { id: "W-003", title: "Connection supervisor and shell/thread sync into t3_kernel::Model", tier: "strong", deps: ["W-002"],
    writes: ["crates/t3-runtime/", "apps/desktop/src/intents.rs", "crates/t3-kernel/src/model.rs"],
    reads: ["packages/client-runtime/src/connection/supervisor.ts", "packages/client-runtime/src/state/threads.ts", "docs/internals/09_connection-runtime.md"],
    accept: ["explicit state machine (enum State + step) for connect/backoff/probe", "sidebar fills from a live server; selecting a thread streams its messages", "Intent::SendMessage and StopTurn reach the server"] },
  { id: "UI-000", title: "Parity capture: screenshot T3 web on the fixture and diff against rt3c", tier: "strong", deps: [],
    writes: ["parity/", "crates/t3-ui/src/primitives/base.rs", "crates/t3-ui/src/palette.rs", "crates/t3-ui/src/type_scale.rs", "crates/t3-ui/src/lib.rs", "crates/t3-ui/assets/", "crates/t3-kernel/src/fixture.rs", "apps/desktop/src/lib.rs"], reads: [UI + "button.tsx", "apps/web/src/index.css", "apps/web/src/components/DevReplayHost.tsx"],
    accept: ["`node parity/capture.mjs <case>` screenshots T3 web (dev server, Replay provider) seeded like t3_kernel::fixture", "`node parity/diff.mjs <case>` writes web | rune | diff PNGs and a pixel-diff %", "palette and button verified against web in both themes"] },
  { id: "K-001", title: "Model: work entries, pending approvals, providers/models and turn diffs", tier: "strong", deps: [],
    writes: ["crates/t3-kernel/", "apps/desktop/src/intents.rs"], reads: ["packages/contracts/src/orchestrationV2.ts", "packages/contracts/src/provider.ts", "packages/contracts/src/checkpointDiff.ts"],
    accept: ["view-model structs and fixture data for each, so the swarm cards that need them can start", "no feature code"] },
  { id: "F-sidebar", title: "Sidebar: projects and their threads (worked example)", tier: "swarm", deps: [], region: "Sidebar",
    writes: ["features/sidebar/"], reads: [W + "Sidebar.tsx", W + "sidebar/SidebarThreadRow.tsx"], accept: ["reference implementation for cards"] },
  { id: "F-sidebar-sections", title: "Sidebar: upstream's three-line thread cards and status sections", tier: "strong", deps: [], region: "Sidebar",
    writes: ["features/sidebar/", "crates/t3-kernel/src/model.rs", "crates/t3-kernel/src/fixture.rs", "parity/fixture.json", "parity/lib/", "parity/cases.mjs"],
    reads: [W + "Sidebar.logic.ts", W + "Sidebar.logic.test.ts", W + "Sidebar.tsx", W + "sidebar/SidebarThreadRow.tsx", W + "sidebar/sidebarRowLayout.ts", W + "sidebar/SidebarListMarkers.tsx", W + "ProjectFavicon.tsx", "packages/client-runtime/src/threadRowLayout.ts", "packages/client-runtime/src/threadRowLayout.test.ts", "packages/client-runtime/src/state/thread-settled.ts"],
    accept: ["each thread is upstream's default card (DEFAULT_STORED_LAYOUT in threadRowLayout.ts): top line project icon/monogram + project name + time or status (Working, Done...); middle line the title; bottom line environment (machine icon + label) + PR/terminals + provider logo. Not a one-line row under a project heading (the old F-sidebar look)", "threads fall into upstream's sections (pinned, active, working, snoozed, settled) per Sidebar.logic.ts; ports resolveSidebarRowLayout and the section logic with their .test.ts cases as Rust tests (the default layout only; the layout editor is out of scope)", "model gains only the thread fields these need (environment label and machine kind, provider, pinned/snoozed/settled override, status); fixture covers each section and each status", "this is upstream's default sidebar. Labs options (the 'boring sidebar' and other experiments) are out of scope for rt3c", "first fix the parity seeding so web threads are not all settled (today every replayed thread lands in a collapsed Settled section, which hides the cards), then the parity rig's sidebar case matches web"] },

  { id: "UI-tokens", title: "t3-ui: status colours, project icon colours and shared icons", tier: "strong", deps: ["F-timeline-markdown", "F-sidebar-chrome"],
    writes: ["crates/t3-ui/", "features/sidebar/", "features/sidebar-chrome/", "features/chat-header/", "features/timeline-messages/", "features/no-active-thread/", "features/settings-shell/"],
    reads: ["apps/web/src/index.css", W + "ProjectFavicon.tsx", W + "ThreadStatusIndicators.tsx"],
    accept: ["Palette gains upstream's info / warning / success / error (+ -foreground) tokens, --secondary-label, the project icon colours and the monogram tile, each checked in palette.rs's matches_chromium test", "the lucide icons features copy (folder, chevrons, git branch, machine kinds, provider logos) move to crates/t3-ui/src/icons.rs and the features use them", "Palette gains a `dark: bool`, a `ring` token, the flattened dark input fills (`input/32`, `input/48`) and shadow colours, so primitives stop detecting dark from `p.bg == BLACK` and stop mixing colours with `over`", "every `TODO(t3-ui)` in crates/t3-ui/ and features/ is resolved or still names a real gap"] },
  // ---- Primitives (swarm) ----
  primitive("badge", "Badge", [UI + "badge.tsx"], ["variants: default, secondary, outline, destructive", "matches web at 1x in light and dark"]),
  primitive("kbd", "Kbd (keyboard shortcut chip)", [UI + "kbd.tsx"], ["renders ⌘K / Ctrl+K from a key list"]),
  primitive("spinner", "Spinner", [UI + "spinner.tsx"], ["spins only while visible; no repaint when idle"]),
  primitive("switch", "Switch", [UI + "switch.tsx"], ["role switch, checked state; thumb slides over 150 ms and track colour fades over 200 ms, as switch.tsx's transitions"]),
  primitive("checkbox", "Checkbox", [UI + "checkbox.tsx"], ["role checkbox, checked and indeterminate"]),
  primitive("input", "Text input", [UI + "input.tsx", UI + "input-group.tsx"], ["placeholder, focus ring in --ring colour, disabled"]),
  primitive("textarea", "Textarea", [UI + "textarea.tsx"], ["grows with content up to a max height, then scrolls"]),
  primitive("tooltip", "Tooltip", [UI + "tooltip.tsx", UI + "shared-tooltip.tsx"], ["hover delay as a rune::machine state machine", "anchored, flips at window edges"]),
  primitive("menu", "Menu / dropdown", [UI + "menu.tsx"], ["anchored popover, keyboard up/down/enter/escape", "separators and disabled items"]),
  primitive("dialog", "Dialog and alert dialog", [UI + "dialog.tsx", UI + "alert-dialog.tsx", UI + "dialog-styles.ts"], ["modal scope traps focus; Escape closes", "the variants in dialog.tsx (default is max-w-lg) and popup styles from dialog-styles.ts"]),
  primitive("select", "Select", [UI + "select.tsx"], ["opens a menu of options, shows the chosen one"]),
  primitive("toast", "Toast stack", [UI + "toast.tsx", UI + "toast.logic.ts"], ["stacking and auto-dismiss timing match toast.logic.ts"]),
  primitive("empty", "Empty state", [UI + "empty.tsx"], ["icon, title, description, action slot"]),

  // ---- Features (swarm) ----
  feature("chat-header", "Chat header: project and thread title", "ChatHeader",
    [C + "ChatHeader.tsx", W + "WorkspaceBreadcrumb.tsx"], [], ["title truncates with an ellipsis", "shows the project name and title from the fixture thread"]),
  feature("timeline-messages", "Timeline: user and assistant message rows (plain text)", "Timeline",
    [C + "MessagesTimeline.tsx", C + "TimelineUserMessageRow.tsx", C + "TimelineAssistantRows.tsx", C + "TimelineRowParts.tsx"],
    [], ["virtual_rows; sticks to bottom", "user bubble and assistant row spacing match web"]),
  feature("timeline-markdown", "Timeline: markdown in assistant messages", "Timeline",
    [W + "ChatMarkdown.tsx", C + "MarkdownCodeBlock.tsx", C + "MarkdownTable.tsx", "apps/web/src/index.css (the .chat-markdown rules)"], ["F-timeline-messages"],
    ["extends features/timeline-messages (no new feature folder): message bodies render through rune-kit's `Markdown` (enable rune-kit's `markdown` feature in that folder's Cargo.toml) wherever upstream renders ChatMarkdown, styled like .chat-markdown", "headings, lists, inline code, code blocks with highlighting, tables, links", "new scenes in that feature: timeline-markdown-default and one per construct worth seeing"], { folder: "timeline-messages" }),
  feature("timeline-work-log", "Timeline: tool calls and work log groups", "Timeline",
    [C + "WorkLog.tsx", C + "TimelineWorkEntryRow.tsx", C + "TimelineWorkGroupRows.tsx", C + "TimelineToolActivityIcon.tsx", "packages/client-runtime/src/work-log/presentation.ts"],
    ["F-timeline-markdown"], ["extends features/timeline-messages (no new feature folder): work-log rows sit in the same virtual list", "a collapsed tool-call group shows the summary label from work-log/presentation.ts and expands on press", "iterates Model::timeline() (t3-kernel model/timeline.rs) and uses the K-001 types as they are; the derivation is already in the kernel"], { extraDeps: ["K-001", "UI-tokens"], folder: "timeline-messages" }),
  feature("timeline-approval", "Timeline: pending approval row and actions", "Timeline",
    [C + "TimelinePendingApprovalRow.tsx", C + "ComposerPendingApprovalActions.tsx", C + "ApprovalText.tsx"],
    ["F-timeline-work-log", "UI-dialog"], ["extends features/timeline-messages (no new feature folder): the approval row sits in the same virtual list", "Approve / Deny push intents"], { extraDeps: ["K-001"], folder: "timeline-messages" }),
  feature("composer", "Composer: prompt box, send and stop", "Composer",
    [C + "ChatComposer.tsx", C + "ComposerSurface.tsx", C + "ComposerPrimaryActions.tsx", "apps/web/src/composerPlaceholder.ts"],
    ["UI-textarea"], ["Enter sends, Shift+Enter newline", "Send becomes Stop while the thread runs", "pushes Intent::SendMessage / StopTurn"]),
  feature("composer-model-picker", "Composer: provider and model picker", "Composer",
    [C + "ProviderModelPicker.tsx", C + "ModelPickerContent.tsx", C + "ModelListRow.tsx", C + "ModelPickerSidebar.tsx"],
    ["F-composer", "UI-menu"], ["extends features/composer (no new feature folder): the picker trigger sits in the composer footer's left side and opens the picker popup", "lists fixture providers and models; filter by typing", "choosing a model pushes Intent::SelectModel"], { extraDeps: ["K-001"], folder: "composer" }),
  // F-thread-status was dropped: F-sidebar-sections draws the status pills (resolveThreadStatusPill).
  // The rest of ThreadStatusIndicators.tsx (PR badges, terminal status, remote machine) needs PR,
  // terminal and environment data in the model first; add a card for it after W-003.
  feature("sidebar-chrome", "Sidebar chrome: header, new thread, search, settings button", "Sidebar",
    [W + "sidebar/SidebarChrome.tsx"], [], ["the header (title, search, new folder, new thread) above the thread list (a Feature with order -10) and the footer icon row below it (a second Feature with a high order), as SidebarChrome.tsx", "settings button pushes Intent::OpenSettings"]),
  feature("no-active-thread", "Home: no thread selected / no projects", "Timeline",
    [W + "NoActiveThreadState.tsx", W + "NoProjectsHero.tsx"], ["UI-empty"], ["shows only on Route::Home"]),
  feature("command-palette", "Command palette (⌘K): threads, projects, actions", "Overlay",
    [W + "CommandPalette.tsx", W + "CommandPaletteContent.tsx", W + "CommandPaletteResults.tsx", W + "CommandPalette.logic.ts"],
    ["UI-dialog", "UI-kbd"], ["fuzzy filter matches CommandPalette.logic.ts on the fixture", "Enter on a thread selects it"]),
  feature("diff-panel", "Right panel: diff of the turn's changes", "RightPanel",
    [W + "DiffPanel.tsx", W + "DiffPanelShell.tsx"], [], ["split and unified views via rune-kit diff"], { extraDeps: ["K-001"] }),
  feature("settings-shell", "Settings: two-pane layout and section nav", "Overlay",
    [S + "SettingsPanels.tsx", S + "SettingsSidebarNav.tsx", S + "settingsLayout.tsx", S + "SettingsGroup.tsx"],
    [], ["shows on Route::Settings; lists every SettingsPage region in order", "Escape pushes Intent::CloseSettings"]),
  feature("settings-appearance", "Settings page: Appearance (theme, light/dark/system)", "SettingsPage",
    [S + "AppearanceSettingsPanel.tsx", S + "ThemeSettings.tsx", S + "settingsLayout.tsx"], ["F-settings-shell", "UI-select"],
    ["the theme mode control pushes Intent::SetTheme(ThemeMode) and the app flips light/dark live", "settingsLayout.tsx (SettingsSection, SettingsRow, ...) is ported once as crates/t3-ui/src/primitives/settings.rs so every settings page shares it"],
    { extraWrites: ["crates/t3-ui/src/primitives/settings.rs", "crates/t3-ui/src/primitives/mod.rs"] }),
  feature("settings-keybindings", "Settings page: Keybindings list", "SettingsPage",
    [S + "KeybindingsSettings.tsx", S + "KeybindingsSettings.logic.ts", "apps/web/src/keybindings.ts"], ["F-settings-shell", "UI-kbd", "F-settings-appearance"], ["read-only list of default bindings grouped like web"]),

  // ---- Follow-ups after the first pass (2026-12-04) ----
  { id: "K-002", title: "Theme: System follows the OS, sidebar shade, settings previews without colour mixing", tier: "strong", deps: [],
    writes: ["crates/t3-ui/", "apps/desktop/src/lib.rs", "apps/desktop/src/shell.rs", "apps/desktop/src/intents.rs", "crates/t3-kernel/src/state.rs", "features/settings-appearance/"],
    reads: ["apps/web/src/index.css", "apps/web/src/hooks/useTheme.ts", S + "ThemeSettings.tsx"],
    accept: ["see parity/cards/K-002.md"] },
  { id: "K-003", title: "Shell: bind upstream default keybindings that rt3c has commands for", tier: "strong", deps: [],
    writes: ["apps/desktop/src/keybindings.rs", "apps/desktop/src/keybindings/", "apps/desktop/src/lib.rs", "apps/desktop/src/intents.rs", "crates/t3-kernel/src/intent.rs", "crates/t3-kernel/src/state.rs", "features/composer/", "features/command-palette/"],
    reads: ["packages/shared/src/keybindings.ts", "apps/web/src/keybindings.ts"],
    accept: ["see parity/cards/K-003.md"] },
  feature("sidebar-header", "Sidebar header: sidebar toggle button and list offset", "Sidebar",
    [W + "sidebar/SidebarChrome.tsx", UI + "sidebar.tsx", C + "ChatHeader.tsx"], [],
    ["extends features/sidebar-chrome (no new feature folder): the header shows the SidebarTrigger (panel-left icon, ghost button) left of the brand exactly as /home/bolt/git/rt3c/parity/out/sidebar/web.png, and pressing it pushes Intent::ToggleSidebar",
     "while the sidebar is closed (s.sidebar_open false) a trigger to reopen it shows where upstream puts it (the chat header area), so the user is never stuck",
     "the thread list starts at the same y as web (today rune draws it about 8 px lower; compare /home/bolt/git/rt3c/parity/out/sidebar/web.png with rune.png there)",
     "the blue starfield band in web.png is upstream's dev/nightly-build backdrop (SidebarStageBackdrop.tsx): out of scope, a release build has none"],
    { folder: "sidebar-chrome", extraWrites: ["features/sidebar/", "features/chat-header/"] }),
  { id: "UI-dialog-top", title: "Dialog: top-anchored popup (command dialog), used by the command palette", tier: "swarm", deps: [],
    writes: ["crates/t3-ui/src/primitives/dialog.rs", "crates/t3-ui/src/primitives/dialog/", "features/command-palette/"],
    reads: [UI + "command.tsx", UI + "dialog.tsx", UI + "dialog-styles.ts", W + "CommandPalette.tsx"],
    accept: ["dialog.rs is 794 lines: first split it into crates/t3-ui/src/primitives/dialog/ (mod.rs plus parts) with no behaviour change",
     "add the placement upstream's CommandDialogPopup uses (anchored near the top of the viewport, not vertically centred) as an option on the dialog primitive, with a story in the gallery",
     "features/command-palette opens with that placement, so its top edge stays put while results filter (check --scene command-palette-default against a filtered scene: the popup's top y must match)"] },
  { id: "UI-menu-keys", title: "Menu: split under the line cap and add keyboard tests", tier: "swarm", deps: [],
    writes: ["crates/t3-ui/src/primitives/menu.rs", "crates/t3-ui/src/primitives/menu/"],
    reads: [UI + "menu.tsx"],
    accept: ["menu.rs is 789 lines and its keyboard test was dropped to fit: split it into crates/t3-ui/src/primitives/menu/ (mod.rs plus parts) with no behaviour change",
     "#[test]s for the menu state machine: ArrowDown/ArrowUp move the highlight and skip disabled items and separators (wrapping as upstream does), Enter activates the highlighted item, Escape closes",
     "gallery snapshots identical before and after the split (--scene ui-gallery and ui-gallery-light)"] },
  { id: "UI-001", title: "Parity: seed upstream threads as Working, Input and Failed like the fixture", tier: "strong", deps: [],
    writes: ["parity/lib/", "parity/capture.mjs", "parity/cases.mjs", "parity/fixture.json", "parity/README.md", "crates/t3-kernel/src/fixture.rs"],
    reads: ["apps/web/src/components/DevReplayHost.tsx", "packages/client-runtime/src/state/threads.ts", W + "Sidebar.logic.ts"],
    accept: ["see parity/cards/UI-001.md"] },
  // ---- Batch 5: gaps the seeded parity captures showed (2026-12-05) ----
  feature("sidebar-settled", "Sidebar: Settled shelf and status pill position", "Sidebar",
    [W + "Sidebar.tsx", W + "Sidebar.logic.ts", W + "sidebar/SidebarListMarkers.tsx", W + "sidebar/SidebarThreadRow.tsx", W + "sidebar/sidebarRowLayout.ts"], [],
    ["extends features/sidebar (no new feature folder): the fixture's settled thread (t-5) shows as upstream's collapsed 'Settled 1' shelf under Snoozed, as /home/bolt/git/rt3c/parity/out/sidebar/web.png shows; today rt3c draws no Settled shelf, so the Working header, its card and Snoozed sit about 44 px lower than web (compare with rune.png and diff.png next to it)",
     "status pills (Done, Failed, Input, Working 2m) end at the same x as web (web's right edge is about x=237 at 256 wide; rt3c's about 242)",
     "re-check with `node parity/diff.mjs sidebar sidebar-light` (it re-renders rt3c and reuses the saved web.png; do NOT run parity/capture.mjs) and report the before/after % (before: 22.17 / 13.53)"],
    { folder: "sidebar" }),
  feature("timeline-working", "Timeline: 'Working for …' row on a running turn", "Timeline",
    [C + "TimelineWorkGroupRows.tsx", C + "MessagesTimeline.tsx", "packages/client-runtime/src/work-log/presentation.ts"], [],
    ["extends features/timeline-messages (no new feature folder): a running thread (fixture t-1) shows upstream's 'Working for 2m 0s' row above the reply with the divider under it, as /home/bolt/git/rt3c/parity/out/window/web.png shows",
     "the elapsed time counts from the turn's start as upstream formats it; it ticks only while the turn runs (a timer at 1 s, never a continuous animation), and a finished turn shows upstream's finished label",
     "the model has no turn start time today: add one to t3_kernel's Thread (or its run/turn type) with fixture data matching web (t-1 started 2m before the fixture's now), and fill it in crates/t3-runtime's thread projection from what the server already sends (the active run's start); port any pure formatting with upstream's test cases"],
    { folder: "timeline-messages", extraWrites: ["crates/t3-kernel/", "crates/t3-runtime/"] }),
  feature("chat-header-icon", "Chat header: the project's coloured icon", "ChatHeader",
    [C + "ChatHeader.tsx", W + "WorkspaceBreadcrumb.tsx", W + "ProjectFavicon.tsx"], [],
    ["extends features/chat-header (no new feature folder): the project crumb shows the same coloured project monogram tile the sidebar cards use (crates/t3-ui palette project colours / monogram), not a folder icon, as /home/bolt/git/rt3c/parity/out/window/web.png shows",
     "everything else in the header stays as is (the three buttons at the top right belong to card K-004)"],
    { folder: "chat-header" }),
  feature("composer-footer", "Composer: attach and dictation buttons", "Composer",
    [C + "ComposerFooterControls.tsx", C + "ComposerSpeechButton.tsx", C + "ChatComposer.tsx", C + "ComposerPrimaryActions.tsx"], [],
    ["extends features/composer (no new feature folder): the footer shows upstream's attach (paperclip) button at the left and the dictation (mic) button left of send, as /home/bolt/git/rt3c/parity/out/window/web.png shows, with upstream's sizes, icons, tooltips and hover states",
     "features can't open files or the microphone: pressing either does nothing yet (say so in a comment); list the missing intents under 'still differs', not 'Blocked on'"],
    { folder: "composer" }),
  { id: "K-004", title: "Thread details card and the chat header's panel layout controls", tier: "strong", deps: [],
    writes: ["features/thread-details/", "features/chat-header/", "crates/t3-kernel/", "crates/t3-runtime/", "apps/desktop/src/", "crates/t3-ui/src/icons.rs"],
    reads: [C + "ThreadDetailsPanel.tsx", C + "ThreadDetailsCard.tsx", C + "threadDetailsItems.ts", C + "threadDetailsCardLayout.ts", C + "PanelLayoutControls.tsx", W + "ChatView.tsx"],
    accept: ["see parity/cards/K-004.md"] },
  { id: "K-005", title: "No colour mixing in primitives, composer and timeline", tier: "strong", deps: ["F-composer-footer", "F-timeline-working"],
    writes: ["crates/t3-ui/", "features/composer/", "features/timeline-messages/"],
    reads: ["apps/web/src/index.css"],
    accept: ["see parity/cards/K-005.md"] },
  // ---- Batch 6: sidebar actions and the last missing tokens (2026-12-05) ----
  { id: "K-006", title: "Sidebar thread actions: intents, server commands, search state", tier: "strong", deps: [],
    writes: ["crates/t3-kernel/", "crates/t3-runtime/", "apps/desktop/src/intents.rs", "apps/desktop/src/keybindings/"],
    reads: [C + "useThreadLifecycle.tsx", W + "Sidebar.tsx", W + "Sidebar.logic.ts", W + "sidebar/SidebarThreadRow.tsx", W + "sidebar/SidebarThreadHeader.tsx"],
    accept: ["see parity/cards/K-006.md"] },
  { id: "K-007", title: "t3-ui: the tokens thread details and text fields still approximate", tier: "strong", deps: [],
    writes: ["crates/t3-ui/", "features/thread-details/"],
    reads: ["apps/web/src/index.css", C + "threadDetailsPanelStyles.ts", UI + "input.tsx", UI + "textarea.tsx"],
    accept: ["see parity/cards/K-007.md"] },
  feature("sidebar-row-actions", "Sidebar: hover snooze/settle controls and the thread context menu", "Sidebar",
    [W + "sidebar/SidebarThreadRow.tsx", W + "Sidebar.tsx", UI + "menu.tsx"], ["K-006", "UI-menu"],
    ["extends features/sidebar (no new feature folder): hovering a thread card shows upstream's default hover controls (snooze with its menu of durations, settle/unsettle) and they push the K-006 intents",
     "right-click (and upstream's other context-menu sources) opens upstream's thread context menu with its default items, built on t3_ui::primitives::menu; items rt3c has no intent for are left out and listed",
     "rename, if upstream's menu has it, edits the title inline as upstream does and pushes the rename intent",
     "scenes for the hover state, the snooze menu and the context menu"],
    { folder: "sidebar" }),
  feature("sidebar-search", "Sidebar: thread search filtering", "Sidebar",
    [W + "sidebar/SidebarThreadHeader.tsx", W + "Sidebar.tsx", W + "Sidebar.logic.ts", W + "sidebar/SidebarChrome.tsx"], ["F-sidebar-row-actions"],
    ["extends features/sidebar and features/sidebar-chrome (no new feature folder): typing in the sidebar's search field filters threads as upstream does (its matching and result rows, SidebarSearchResultRow), through the search state K-006 added to AppState (sidebar-chrome writes it via its intent; the list reads it)",
     "Escape clears it; an empty result shows upstream's empty text; selecting a result opens the thread"],
    { folder: "sidebar", extraWrites: ["features/sidebar-chrome/"] }),
  feature("sidebar-reorder", "Sidebar: drag to reorder pinned and active threads", "Sidebar",
    [W + "Sidebar.tsx", W + "sidebar/SidebarThreadRow.tsx", W + "sidebar/SidebarListMarkers.tsx"], ["F-sidebar-search"],
    ["extends features/sidebar (no new feature folder): dragging a pinned or active card reorders it within its section with upstream's drag preview and drop marker, and pushes the K-006 reorder intent; search results can't be dragged (as upstream)",
     "the drag is a rune::machine state machine (idle, pressed, dragging) per CLAUDE.md; check Rune's drag support in /home/bolt/git/refs/rune first",
     "a scripted --script drag scene shows the marker mid-drag"],
    { folder: "sidebar" }),
];

const path = join(here, "ledger.json");
const old = existsSync(path) ? JSON.parse(readFileSync(path, "utf8")) : { cards: [] };
const status = new Map(old.cards.map((c) => [c.id, c.status]));
const upstream = readFileSync(join(here, "..", "UPSTREAM"), "utf8").trim();
const out = { upstream, cards: cards.map((c) => ({ status: status.get(c.id) ?? "todo", ...c })) };
const ids = new Set(cards.map((c) => c.id));
for (const c of cards) for (const d of c.deps) if (!ids.has(d)) throw new Error(`${c.id} depends on unknown ${d}`);
writeFileSync(path, JSON.stringify(out, null, 2) + "\n");
console.log(`ledger.json: ${cards.length} cards`);
