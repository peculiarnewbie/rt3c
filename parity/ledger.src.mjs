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
const feature = (id, title, region, reads, deps, accept, { extraDeps = [] } = {}) => ({
  id: `F-${id}`, title, tier: "swarm", deps: [...deps, ...extraDeps], region,
  writes: [`features/${id}/`], reads, accept,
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
    writes: ["crates/t3-kernel/"], reads: ["packages/contracts/src/orchestrationV2.ts", "packages/contracts/src/provider.ts", "packages/contracts/src/checkpointDiff.ts"],
    accept: ["view-model structs and fixture data for each, so the swarm cards that need them can start", "no feature code"] },
  { id: "F-sidebar", title: "Sidebar: projects and their threads (worked example)", tier: "swarm", deps: [], region: "Sidebar",
    writes: ["features/sidebar/"], reads: [W + "Sidebar.tsx", W + "sidebar/SidebarThreadRow.tsx"], accept: ["reference implementation for cards"] },
  { id: "F-sidebar-sections", title: "Sidebar: upstream's three-line thread cards and status sections", tier: "strong", deps: [], region: "Sidebar",
    writes: ["features/sidebar/", "crates/t3-kernel/src/model.rs", "crates/t3-kernel/src/state.rs", "crates/t3-kernel/src/fixture.rs", "parity/fixture.json", "parity/lib/", "parity/cases.mjs"],
    reads: [W + "Sidebar.logic.ts", W + "Sidebar.logic.test.ts", W + "Sidebar.tsx", W + "sidebar/SidebarThreadRow.tsx", W + "sidebar/sidebarRowLayout.ts", W + "sidebar/SidebarListMarkers.tsx", W + "ProjectFavicon.tsx", "packages/client-runtime/src/threadRowLayout.ts", "packages/client-runtime/src/threadRowLayout.test.ts", "packages/client-runtime/src/state/thread-settled.ts"],
    accept: ["each thread is upstream's default card (DEFAULT_STORED_LAYOUT in threadRowLayout.ts): top line project icon/monogram + project name + time or status (Working, Done...); middle line the title; bottom line environment (machine icon + label) + PR/terminals + provider logo. Not a one-line row under a project heading (the old F-sidebar look)", "threads fall into upstream's sections (pinned, active, working, snoozed, settled) per Sidebar.logic.ts; ports resolveSidebarRowLayout and the section logic with their .test.ts cases as Rust tests (the default layout only; the layout editor is out of scope)", "model gains only the thread fields these need (environment label and machine kind, provider, pinned/snoozed/settled override, status); fixture covers each section and each status", "this is upstream's DEFAULT sidebar (client setting boringSidebarEnabled = false). Add the client settings boring_sidebar_enabled and boring_sidebar_multiline_rows (both default false, as packages/contracts/src/settings.ts) to AppState for card F-sidebar-boring; don't build boring mode here", "first fix the parity seeding so web threads are not all settled (today every replayed thread lands in a collapsed Settled section, which hides the cards), then the parity rig's sidebar case matches web"] },
  { id: "F-sidebar-boring", title: "Sidebar: the Labs 'boring sidebar' (project folders)", tier: "swarm", deps: ["F-sidebar-sections"], region: "Sidebar",
    writes: ["features/sidebar/"],
    reads: [W + "Sidebar.tsx", W + "Sidebar.logic.ts", W + "Sidebar.logic.test.ts", W + "sidebar/SidebarProjectFolderHeader.tsx", W + "settings/LabsSettingsPanel.tsx"],
    accept: ["when s.settings boring_sidebar_enabled is on: pinned threads on top, then one folder per project (project icon, name, chevron, closed-folder status dot) with one-line thread rows (title, time or status), then Snoozed and Settled below, as upstream", "boring_sidebar_multiline_rows switches folder rows to the multi-line card", "folder logic from Sidebar.logic.ts with its test cases as Rust tests", "scenes: sidebar-boring, sidebar-boring-multiline, a closed folder"] },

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
    [W + "ChatMarkdown.tsx", C + "MarkdownCodeBlock.tsx", C + "MarkdownTable.tsx"], ["F-timeline-messages"],
    ["headings, lists, inline code, code blocks with highlighting, tables, links", "uses rune-kit's markdown feature"]),
  feature("timeline-work-log", "Timeline: tool calls and work log groups", "Timeline",
    [C + "WorkLog.tsx", C + "TimelineWorkEntryRow.tsx", C + "TimelineWorkGroupRows.tsx", C + "TimelineToolActivityIcon.tsx", "packages/client-runtime/src/work-log/presentation.ts"],
    ["F-timeline-messages"], ["a collapsed tool-call group shows the summary label from work-log/presentation.ts and expands on press"], { extraDeps: ["K-001"] }),
  feature("timeline-approval", "Timeline: pending approval row and actions", "Timeline",
    [C + "TimelinePendingApprovalRow.tsx", C + "ComposerPendingApprovalActions.tsx", C + "ApprovalText.tsx"],
    ["F-timeline-messages", "UI-dialog"], ["Approve / Deny push intents"], { extraDeps: ["K-001"] }),
  feature("composer", "Composer: prompt box, send and stop", "Composer",
    [C + "ChatComposer.tsx", C + "ComposerSurface.tsx", C + "ComposerPrimaryActions.tsx", "apps/web/src/composerPlaceholder.ts"],
    ["UI-textarea"], ["Enter sends, Shift+Enter newline", "Send becomes Stop while the thread runs", "pushes Intent::SendMessage / StopTurn"]),
  feature("composer-model-picker", "Composer: provider and model picker", "Composer",
    [C + "ProviderModelPicker.tsx", C + "ModelPickerContent.tsx", C + "ModelListRow.tsx", C + "ModelPickerSidebar.tsx"],
    ["F-composer", "UI-menu"], ["lists fixture providers and models; filter by typing"], { extraDeps: ["K-001"] }),
  feature("thread-status", "Thread status indicators (running, needs input, failed)", "Sidebar",
    [W + "ThreadStatusIndicators.tsx", C + "ThreadStatusLine.tsx"], ["UI-spinner"], ["replaces the sidebar's plain status dot with the web indicators"]),
  feature("sidebar-chrome", "Sidebar chrome: header, new thread, search, settings button", "Sidebar",
    [W + "sidebar/SidebarChrome.tsx"], [], ["order -10 so it sits above the thread list", "settings button pushes Intent::OpenSettings"]),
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
    [S + "AppearanceSettingsPanel.tsx", S + "ThemeSettings.tsx"], ["F-settings-shell", "UI-select"], ["switching theme flips AppState::dark live"]),
  feature("settings-keybindings", "Settings page: Keybindings list", "SettingsPage",
    [S + "KeybindingsSettings.tsx", S + "KeybindingsSettings.logic.ts", "apps/web/src/keybindings.ts"], ["F-settings-shell", "UI-kbd"], ["read-only list of default bindings grouped like web"]),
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
