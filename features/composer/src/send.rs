//! What counts as something to send, and how the sent text is trimmed.
//!
//! Upstream splits this across two files. `apps/web/src/components/chat/composerSend.logic.ts`
//! (`UPSTREAM`) only gates sends on attachments, loaded machines, multiple models and pending
//! approvals, none of which the default composer or `t3-kernel` has yet. The sendable/trim logic
//! itself lives in `apps/web/src/components/ChatView.logic.ts`, `deriveComposerSendState`:
//! `trimmedPrompt = stripInlineContextReferences(prompt).trim()` and `hasSendableContent` is true
//! when that text is non-empty (or an attachment exists). With no chips in this composer,
//! stripping inline references leaves the plain `.trim()`.
//!
//! Upstream's test case (`ChatView.logic.test.ts`) trims the text around an expired terminal
//! reference; the whitespace cases below are the part this composer carries.

/// Upstream `prompt.trim()`: the text sent, without leading or trailing whitespace.
pub(crate) fn trimmed_prompt(prompt: &str) -> &str {
    prompt.trim()
}

/// Upstream `hasSendableContent`: text (after trimming) is enough to send.
pub(crate) fn has_sendable_content(prompt: &str) -> bool {
    !trimmed_prompt(prompt).is_empty()
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Key, KeyEvent, Mods, TextEdit};

    #[test]
    fn trims_surrounding_whitespace() {
        assert_eq!(trimmed_prompt("  ship it  "), "ship it");
        assert_eq!(trimmed_prompt("\n\t yoo  waddup \r\n"), "yoo  waddup");
    }

    #[test]
    fn whitespace_only_is_not_sendable() {
        for prompt in ["", " ", "\n", " \t\r\n "] {
            assert!(!has_sendable_content(prompt), "{prompt:?} is not sendable");
        }
    }

    #[test]
    fn text_is_sendable() {
        assert!(has_sendable_content("ship it"));
        assert!(has_sendable_content("  ship it\n"));
    }

    /// The field's key routing (upstream `composerSubmissionIntentForKey` default: plain Enter
    /// submits): Enter asks the composer to send, Shift+Enter breaks the line instead.
    #[test]
    fn enter_submits_and_shift_enter_breaks_the_line() {
        let enter = KeyEvent {
            key: Key::Enter,
            mods: Mods::default(),
        };
        let mut edit = TextEdit::new("ship it");
        assert!(edit.key(&enter, None).submit);

        let shift_enter = KeyEvent {
            key: Key::Enter,
            mods: Mods {
                shift: true,
                ..Mods::default()
            },
        };
        let mut edit = TextEdit::new("ship it");
        assert!(!edit.key(&shift_enter, None).submit);
        assert_eq!(edit.text, "ship it\n");
    }
}
