//! The files a turn changed, for the diff panel: per turn, each file's path, change kind,
//! line counts and hunks of typed lines.
//!
//! Upstream: `apps/web/src/components/DiffPanel.tsx` fetches a turn's patch
//! (`orchestration.getTurnDiff`, `ThreadTurnDiff` in `packages/contracts/src/checkpointDiff.ts`)
//! and parses it with `@pierre/diffs`; [`parse_patch`] is that parse, and
//! [`super::order_diff_files_for_review`] the order files are listed in. Git branch, commit and
//! uncommitted views and per-repository sections are not modelled yet.

use super::diff_order::order_diff_files_for_review;

/// A run (turn) id, as the server names it (`RunId`).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RunId(pub String);

/// How a file changed (`@pierre/diffs` `FileDiffMetadata.type`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FileChange {
    Added,
    #[default]
    Modified,
    Deleted,
    /// Moved from [`DiffFile::old_path`], maybe with edits (then it has hunks).
    Renamed,
}

/// One line of a hunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffLineKind {
    Context,
    Added,
    Removed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub kind: DiffLineKind,
    /// The line without its `+`, `-` or space prefix, nor its newline.
    pub text: String,
    /// Line number in the old file; `None` for an added line.
    pub old_line: Option<u32>,
    /// Line number in the new file; `None` for a removed line.
    pub new_line: Option<u32>,
    /// Followed by "\ No newline at end of file".
    pub no_newline: bool,
}

/// One `@@ -a,b +c,d @@ context` block.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffHunk {
    pub old_start: u32,
    pub old_count: u32,
    pub new_start: u32,
    pub new_count: u32,
    /// The text after the second `@@`, usually the enclosing function; may be empty.
    pub context: String,
    pub lines: Vec<DiffLine>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DiffFile {
    /// The path after the change, relative to the repository (the old path for a deletion).
    pub path: String,
    /// The path before a rename.
    pub old_path: Option<String>,
    pub change: FileChange,
    /// Lines added and removed, for the `+12 −3` label.
    pub additions: u32,
    pub deletions: u32,
    /// "Binary files differ": no hunks to show.
    pub binary: bool,
    pub hunks: Vec<DiffHunk>,
}

/// A turn's patch as the panel has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum TurnPatch {
    /// Not fetched yet.
    #[default]
    Loading,
    /// The request failed; the message to show.
    Failed(String),
    Loaded {
        /// In review order ([`super::order_diff_files_for_review`]). Empty: no net changes.
        files: Vec<DiffFile>,
        /// The server cut the patch at its size limit; the panel says so.
        truncated: bool,
    },
}

impl TurnPatch {
    /// Parses a turn's patch as the server sends it and orders its files for review.
    pub fn from_diff(diff: &str) -> Self {
        let (body, truncated) = match diff.strip_suffix(CHECKPOINT_DIFF_TRUNCATED_MARKER) {
            Some(body) => (body, true),
            None => (diff, false),
        };
        TurnPatch::Loaded {
            files: order_diff_files_for_review(parse_patch(body)),
            truncated,
        }
    }

    pub fn files(&self) -> &[DiffFile] {
        match self {
            TurnPatch::Loaded { files, .. } => files,
            _ => &[],
        }
    }
}

/// Upstream `CHECKPOINT_DIFF_TRUNCATED_MARKER`: ends a patch the server cut off.
pub const CHECKPOINT_DIFF_TRUNCATED_MARKER: &str = "\n\n[truncated]";

/// One turn's changes in the selected thread (upstream's checkpoint summary plus its patch).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TurnDiff {
    pub run: RunId,
    /// The turn's number in the thread: the panel's "Turn 3".
    pub turn_count: u32,
    pub completed_at_ms: i64,
    pub patch: TurnPatch,
}

impl TurnDiff {
    /// Added and removed lines over every file, for the header's `+N −M`.
    pub fn totals(&self) -> (u32, u32) {
        self.patch
            .files()
            .iter()
            .fold((0, 0), |(a, d), f| (a + f.additions, d + f.deletions))
    }
}

/// `@@ -1,5 +1,6 @@ fn x` → (1, 5, 1, 6, "fn x"). A missing count is 1.
fn parse_hunk_header(line: &str) -> Option<DiffHunk> {
    let rest = line.strip_prefix("@@ -")?;
    let (ranges, context) = rest.split_once(" @@")?;
    let (old, new) = ranges.split_once(" +")?;
    let range = |r: &str| -> Option<(u32, u32)> {
        match r.split_once(',') {
            Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
            None => Some((r.parse().ok()?, 1)),
        }
    };
    let (old_start, old_count) = range(old)?;
    let (new_start, new_count) = range(new)?;
    Some(DiffHunk {
        old_start,
        old_count,
        new_start,
        new_count,
        context: context.trim().to_string(),
        lines: Vec::new(),
    })
}

/// A path from a `---`/`+++` line or a `diff --git` header: without its `a/`/`b/` prefix, its
/// quotes and any tab-separated timestamp. `None` for `/dev/null`.
fn clean_path(raw: &str) -> Option<String> {
    let raw = raw.split('\t').next().unwrap_or(raw).trim_end();
    let raw = raw
        .strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(raw);
    if raw == "/dev/null" {
        return None;
    }
    let path = raw
        .strip_prefix("a/")
        .or_else(|| raw.strip_prefix("b/"))
        .unwrap_or(raw);
    Some(path.to_string())
}

/// The two paths of `diff --git a/x b/y`, split at the ` b/` that leaves equal halves when it can.
fn git_header_paths(rest: &str) -> (String, String) {
    let candidates: Vec<usize> = rest.match_indices(" b/").map(|(i, _)| i).collect();
    let pick = candidates
        .iter()
        .copied()
        .find(|&i| rest[..i].strip_prefix("a/") == Some(&rest[i + 3..]))
        .or(candidates.first().copied());
    match pick {
        Some(i) => (
            clean_path(&rest[..i]).unwrap_or_default(),
            clean_path(&rest[i + 1..]).unwrap_or_default(),
        ),
        None => (rest.to_string(), rest.to_string()),
    }
}

/// Parses a unified diff (as `git diff` prints it) into files. Files keep the patch's order.
pub fn parse_patch(patch: &str) -> Vec<DiffFile> {
    let mut files: Vec<DiffFile> = Vec::new();
    // Line numbers the next hunk line takes, and the lines left in the current hunk.
    let (mut old_no, mut new_no) = (0u32, 0u32);
    let (mut old_left, mut new_left) = (0u32, 0u32);
    for line in patch.lines() {
        let in_hunk = old_left > 0 || new_left > 0;
        if let Some(rest) = line.strip_prefix("diff --git ") {
            let (old, new) = git_header_paths(rest);
            files.push(DiffFile {
                old_path: (old != new).then_some(old),
                path: new,
                ..DiffFile::default()
            });
            (old_left, new_left) = (0, 0);
            continue;
        }
        if in_hunk {
            let Some(file) = files.last_mut() else {
                continue;
            };
            let Some(hunk) = file.hunks.last_mut() else {
                continue;
            };
            let (kind, text) = match line.chars().next() {
                Some('+') => (DiffLineKind::Added, &line[1..]),
                Some('-') => (DiffLineKind::Removed, &line[1..]),
                Some(' ') => (DiffLineKind::Context, &line[1..]),
                // An empty line inside a hunk is a blank context line some tools strip.
                None => (DiffLineKind::Context, ""),
                Some('\\') => {
                    if let Some(last) = hunk.lines.last_mut() {
                        last.no_newline = true;
                    }
                    continue;
                }
                Some(_) => {
                    (old_left, new_left) = (0, 0);
                    continue;
                }
            };
            let (old_line, new_line) = match kind {
                DiffLineKind::Added => (None, Some(new_no)),
                DiffLineKind::Removed => (Some(old_no), None),
                DiffLineKind::Context => (Some(old_no), Some(new_no)),
            };
            if old_line.is_some() {
                old_no += 1;
                old_left = old_left.saturating_sub(1);
            }
            if new_line.is_some() {
                new_no += 1;
                new_left = new_left.saturating_sub(1);
            }
            match kind {
                DiffLineKind::Added => file.additions += 1,
                DiffLineKind::Removed => file.deletions += 1,
                DiffLineKind::Context => {}
            }
            hunk.lines.push(DiffLine {
                kind,
                text: text.to_string(),
                old_line,
                new_line,
                no_newline: false,
            });
            continue;
        }
        if line.starts_with("\\") {
            if let Some(last) = files
                .last_mut()
                .and_then(|f| f.hunks.last_mut())
                .and_then(|h| h.lines.last_mut())
            {
                last.no_newline = true;
            }
            continue;
        }
        if line.starts_with("--- ") && files.last().is_none_or(|f| !f.hunks.is_empty()) {
            // A patch without `diff --git` headers: each `---` starts a file.
            files.push(DiffFile::default());
        }
        let Some(file) = files.last_mut() else {
            continue;
        };
        if let Some(hunk) = parse_hunk_header(line) {
            (old_no, new_no) = (hunk.old_start, hunk.new_start);
            (old_left, new_left) = (hunk.old_count, hunk.new_count);
            file.hunks.push(hunk);
        } else if line.starts_with("new file mode") {
            file.change = FileChange::Added;
        } else if line.starts_with("deleted file mode") {
            file.change = FileChange::Deleted;
        } else if let Some(from) = line.strip_prefix("rename from ") {
            file.change = FileChange::Renamed;
            file.old_path = Some(from.to_string());
        } else if let Some(to) = line.strip_prefix("rename to ") {
            file.change = FileChange::Renamed;
            file.path = to.to_string();
        } else if line.starts_with("Binary files ") || line == "GIT binary patch" {
            file.binary = true;
        } else if let Some(old) = line.strip_prefix("--- ") {
            match clean_path(old) {
                Some(old) => {
                    if file.path.is_empty() {
                        file.path = old;
                    }
                }
                None => file.change = FileChange::Added,
            }
        } else if let Some(new) = line.strip_prefix("+++ ") {
            match clean_path(new) {
                Some(new) => file.path = new,
                None => file.change = FileChange::Deleted,
            }
        }
    }
    for file in &mut files {
        if file.change != FileChange::Renamed {
            file.old_path = None;
        }
    }
    files
}

#[cfg(test)]
mod tests {
    use super::*;

    const PATCH: &str = "\
diff --git a/src/login.ts b/src/login.ts
index 1111111..2222222 100644
--- a/src/login.ts
+++ b/src/login.ts
@@ -1,4 +1,5 @@ export function login()
 import { form } from \"./form\";
-await click(\"Sign in\");
+await form.ready();
+await click(\"Sign in\");

 done();
@@ -20,2 +21,2 @@
-old tail
+new tail
\\ No newline at end of file
diff --git a/docs/new.md b/docs/new.md
new file mode 100644
index 0000000..3333333
--- /dev/null
+++ b/docs/new.md
@@ -0,0 +1,2 @@
+# New
+Text
diff --git a/old.txt b/old.txt
deleted file mode 100644
--- a/old.txt
+++ /dev/null
@@ -1 +0,0 @@
-gone
diff --git a/a/b.ts b/a/c.ts
similarity index 90%
rename from a/b.ts
rename to a/c.ts
--- a/a/b.ts
+++ b/a/c.ts
@@ -3 +3 @@
-x
+y
diff --git a/img.png b/img.png
Binary files a/img.png and b/img.png differ
";

    #[test]
    fn parses_every_change_kind() {
        let files = parse_patch(PATCH);
        let summary: Vec<_> = files
            .iter()
            .map(|f| (f.path.as_str(), f.change, f.additions, f.deletions))
            .collect();
        assert_eq!(
            summary,
            [
                ("src/login.ts", FileChange::Modified, 3, 2),
                ("docs/new.md", FileChange::Added, 2, 0),
                ("old.txt", FileChange::Deleted, 0, 1),
                ("a/c.ts", FileChange::Renamed, 1, 1),
                ("img.png", FileChange::Modified, 0, 0),
            ]
        );
        assert_eq!(files[3].old_path.as_deref(), Some("a/b.ts"));
        assert_eq!(files[0].old_path, None);
        assert!(files[4].binary);
    }

    #[test]
    fn numbers_lines_and_reads_hunk_headers() {
        let files = parse_patch(PATCH);
        let login = &files[0];
        assert_eq!(login.hunks.len(), 2);
        let first = &login.hunks[0];
        assert_eq!(first.context, "export function login()");
        assert_eq!((first.old_start, first.new_start), (1, 1));
        let lines: Vec<_> = first
            .lines
            .iter()
            .map(|l| (l.kind, l.old_line, l.new_line, l.text.as_str()))
            .collect();
        assert_eq!(
            lines,
            [
                (
                    DiffLineKind::Context,
                    Some(1),
                    Some(1),
                    "import { form } from \"./form\";"
                ),
                (
                    DiffLineKind::Removed,
                    Some(2),
                    None,
                    "await click(\"Sign in\");"
                ),
                (DiffLineKind::Added, None, Some(2), "await form.ready();"),
                (
                    DiffLineKind::Added,
                    None,
                    Some(3),
                    "await click(\"Sign in\");"
                ),
                (DiffLineKind::Context, Some(3), Some(4), ""),
                (DiffLineKind::Context, Some(4), Some(5), "done();"),
            ]
        );
        let second = &login.hunks[1];
        assert_eq!(second.lines[1].new_line, Some(21));
        assert!(second.lines[1].no_newline);
        assert_eq!(files[2].hunks[0].old_count, 1);
    }

    #[test]
    fn truncated_patch() {
        let patch = TurnPatch::from_diff(&format!("{PATCH}{CHECKPOINT_DIFF_TRUNCATED_MARKER}"));
        let TurnPatch::Loaded { files, truncated } = &patch else {
            panic!("loaded")
        };
        assert!(truncated);
        assert_eq!(files.len(), 5);
        assert_eq!(TurnPatch::from_diff("").files().len(), 0);
    }

    #[test]
    fn plain_unified_diff_without_git_headers() {
        let files = parse_patch("--- a/x.txt\n+++ b/x.txt\n@@ -1 +1 @@\n-a\n+b\n");
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].path, "x.txt");
        assert_eq!((files[0].additions, files[0].deletions), (1, 1));
    }
}
