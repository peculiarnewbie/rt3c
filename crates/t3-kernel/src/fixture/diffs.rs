//! The turn diffs of [`super::WORK_THREAD`]: turn 3 adds, modifies (in several hunks), deletes
//! and renames files; turn 2 modifies two files; turn 1 is still loading.

use super::{MIN, NOW_MS};
use crate::model::*;

const TURN_3: &str = r#"diff --git a/src/login.test.ts b/src/login.test.ts
index 5a1c2e4..9b8d7f0 100644
--- a/src/login.test.ts
+++ b/src/login.test.ts
@@ -1,8 +1,8 @@
 import { expect, test } from "@playwright/test";
-import { waitForHydration } from "./legacyWait";
+import { formReady } from "./formReady";
 import { users } from "../test/fixture-data/users.json";
 
 test("signs in", async ({ page }) => {
   await page.goto("/login");
-  await waitForHydration(page, 500);
+  await formReady(page);
   await page.getByLabel("Email").fill(users.alice.email);
@@ -24,8 +24,11 @@ test("signs out", async ({ page }) => {
   await page.getByRole("button", { name: "Sign out" }).click();
   await expect(page).toHaveURL("/login");
 });
 
-test("remembers the email", async ({ page }) => {
-  await waitForHydration(page, 500);
+test("remembers the email", async ({ page, context }) => {
+  await formReady(page);
+  await page.getByLabel("Remember me").check();
+  await page.reload();
+  await formReady(page);
   await expect(page.getByLabel("Email")).toHaveValue(users.alice.email);
 });
diff --git a/src/formReady.ts b/src/formReady.ts
new file mode 100644
index 0000000..c3f1a92
--- /dev/null
+++ b/src/formReady.ts
@@ -0,0 +1,7 @@
+import type { Page } from "@playwright/test";
+
+/** Resolves once the login form has hydrated and can take input. */
+export async function formReady(page: Page): Promise<void> {
+  await page.locator("form[data-ready='true']").waitFor();
+}
+
diff --git a/src/legacyWait.ts b/src/legacyWait.ts
deleted file mode 100644
index 7e2d9b1..0000000
--- a/src/legacyWait.ts
+++ /dev/null
@@ -1,6 +0,0 @@
-import type { Page } from "@playwright/test";
-
-/** Waits a fixed time for hydration. Flaky: prefer formReady. */
-export async function waitForHydration(page: Page, ms: number): Promise<void> {
-  await page.waitForTimeout(ms);
-}
diff --git a/test/fixtures/users.json b/test/fixture-data/users.json
similarity index 88%
rename from test/fixtures/users.json
rename to test/fixture-data/users.json
index 4b5e6a1..d0c9e37 100644
--- a/test/fixtures/users.json
+++ b/test/fixture-data/users.json
@@ -1,5 +1,5 @@
 {
   "alice": {
-    "email": "alice@example.com",
+    "email": "alice@example.test",
     "password": "correct horse"
   }
"#;

const TURN_2: &str = r#"diff --git a/src/form.ts b/src/form.ts
index 2d4f6a8..8e1b3c5 100644
--- a/src/form.ts
+++ b/src/form.ts
@@ -12,6 +12,7 @@ export function mountLoginForm(root: HTMLElement) {
   const form = root.querySelector("form");
   if (!form) return;
   hydrate(form);
+  form.dataset.ready = "true";
 }
 
 function hydrate(form: HTMLFormElement) {
diff --git a/src/login.test.ts b/src/login.test.ts
index 0f3e9d2..5a1c2e4 100644
--- a/src/login.test.ts
+++ b/src/login.test.ts
@@ -6,3 +6,3 @@ test("signs in", async ({ page }) => {
   await page.goto("/login");
-  await page.getByRole("button", { name: "Sign in" }).click();
+  await waitForHydration(page, 500);
   await page.getByLabel("Email").fill(users.alice.email);
"#;

/// Newest first, as `Model::turn_diffs` lists them.
pub fn turn_diffs() -> Vec<TurnDiff> {
    vec![
        TurnDiff {
            run: RunId("r-3".into()),
            turn_count: 3,
            completed_at_ms: NOW_MS - MIN,
            patch: TurnPatch::from_diff(TURN_3),
        },
        TurnDiff {
            run: RunId("r-2".into()),
            turn_count: 2,
            completed_at_ms: NOW_MS - 18 * MIN,
            patch: TurnPatch::from_diff(TURN_2),
        },
        TurnDiff {
            run: RunId("r-1".into()),
            turn_count: 1,
            completed_at_ms: NOW_MS - 28 * MIN,
            patch: TurnPatch::Loading,
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turn_three_covers_every_change_kind() {
        let diffs = turn_diffs();
        let files = diffs[0].patch.files();
        let kinds: Vec<_> = files.iter().map(|f| (f.path.as_str(), f.change)).collect();
        // Review order: formReady.ts before the test that imports it.
        assert_eq!(
            kinds,
            [
                ("src/formReady.ts", FileChange::Added),
                ("src/legacyWait.ts", FileChange::Deleted),
                ("src/login.test.ts", FileChange::Modified),
                ("test/fixture-data/users.json", FileChange::Renamed),
            ]
        );
        let test = &files[2];
        assert_eq!(test.hunks.len(), 2);
        assert_eq!((test.additions, test.deletions), (7, 4));
        assert_eq!(diffs[0].totals(), (15, 11));
    }
}
