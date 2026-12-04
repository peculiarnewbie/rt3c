//! Keybinding rules: parsing a key string and a `when` clause, and resolving a key press to a
//! command. Ported from upstream (`UPSTREAM`): `parseKeybindingShortcut`,
//! `parseKeybindingWhenExpression` and `compileResolvedKeybindingRule` in
//! `packages/shared/src/keybindings.ts`, and `resolveShortcutCommand` / `evaluateWhenNode` in
//! `apps/web/src/keybindings.ts`.
//!
//! Matching a press against a shortcut (`matchesKeybindingShortcut` in
//! `packages/shared/src/keybindingMatching.ts`) is Rune's [`Chord`]: `mod` is ⌘ on macOS and
//! Ctrl elsewhere, every modifier must match exactly, and the key follows the user's layout
//! (with the US physical key as a fallback), as upstream's `code`-based fallbacks do.

use std::sync::OnceLock;

use rune::Chord;

use super::defaults::DEFAULT_KEYBINDINGS;

/// Upstream `MAX_WHEN_EXPRESSION_DEPTH` (`packages/contracts/src/keybindings.ts`).
const MAX_WHEN_EXPRESSION_DEPTH: usize = 64;
/// Upstream `MAX_KEYBINDINGS_COUNT`.
const MAX_KEYBINDINGS_COUNT: usize = 256;

/// Upstream `KeybindingShortcut`: a key and the modifiers written with it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shortcut {
    pub key: String,
    pub meta: bool,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// `mod`: ⌘ on macOS, Ctrl elsewhere.
    pub mod_key: bool,
}

/// Upstream `KeybindingWhenNode`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum When {
    Id(String),
    Not(Box<When>),
    And(Box<When>, Box<When>),
    Or(Box<When>, Box<When>),
}

/// The state a `when` clause reads. Upstream builds it per event (`resolveContext` plus each
/// scope's `context()`); an identifier it lacks reads as false.
#[derive(Clone, Copy, Debug, Default)]
pub struct Context {
    pub terminal_focus: bool,
    pub terminal_open: bool,
    pub preview_focus: bool,
    pub preview_open: bool,
    pub is_web: bool,
    pub is_desktop: bool,
    pub is_mac: bool,
    pub editable_focus: bool,
    pub model_picker_open: bool,
    pub right_panel_open: bool,
    pub composer_focus: bool,
    pub turn_running: bool,
    pub draft_thread_route: bool,
    pub usage_page_open: bool,
}

impl Context {
    fn flag(&self, name: &str) -> bool {
        match name {
            "true" => true,
            "terminalFocus" => self.terminal_focus,
            "terminalOpen" => self.terminal_open,
            "previewFocus" => self.preview_focus,
            "previewOpen" => self.preview_open,
            "isWeb" => self.is_web,
            "isDesktop" => self.is_desktop,
            "isMac" => self.is_mac,
            "editableFocus" => self.editable_focus,
            "modelPickerOpen" => self.model_picker_open,
            "rightPanelOpen" => self.right_panel_open,
            "composerFocus" => self.composer_focus,
            "turnRunning" => self.turn_running,
            "draftThreadRoute" => self.draft_thread_route,
            "usagePageOpen" => self.usage_page_open,
            // "false", and anything the context does not set.
            _ => false,
        }
    }
}

/// Upstream `ResolvedKeybindingRule`, plus the Rune chord that matches its shortcut.
#[derive(Clone, Debug)]
pub struct Rule {
    pub command: String,
    pub when: Option<When>,
    chord: Chord,
}

fn normalize_key_token(token: &str) -> &str {
    match token {
        "space" => " ",
        "esc" => "escape",
        other => other,
    }
}

/// Upstream `parseKeybindingShortcut`: "mod+shift+k", "mod++" (the plus key), "mod+space".
pub fn parse_shortcut(value: &str) -> Option<Shortcut> {
    let lower = value.to_lowercase();
    let mut tokens: Vec<&str> = lower.split('+').map(str::trim).collect();
    let mut trailing_empty = 0;
    while tokens.last() == Some(&"") {
        trailing_empty += 1;
        tokens.pop();
    }
    if trailing_empty == 2 {
        tokens.push("+");
    } else if trailing_empty != 0 {
        return None;
    }
    if tokens.is_empty() || tokens.iter().any(|token| token.is_empty()) {
        return None;
    }
    let mut shortcut = Shortcut::default();
    let mut key: Option<&str> = None;
    for token in tokens {
        match token {
            "cmd" | "meta" => shortcut.meta = true,
            "ctrl" | "control" => shortcut.ctrl = true,
            "shift" => shortcut.shift = true,
            "alt" | "option" => shortcut.alt = true,
            "mod" => shortcut.mod_key = true,
            _ => {
                if key.is_some() || token.chars().any(char::is_whitespace) {
                    return None;
                }
                key = Some(normalize_key_token(token));
            }
        }
    }
    shortcut.key = key?.to_owned();
    Some(shortcut)
}

#[derive(Clone, Debug, PartialEq)]
enum Token {
    Id(String),
    Not,
    And,
    Or,
    LParen,
    RParen,
}

fn tokenize_when(expression: &str) -> Option<Vec<Token>> {
    let mut tokens = Vec::new();
    let mut rest = expression;
    while let Some(current) = rest.chars().next() {
        if current.is_whitespace() {
            rest = &rest[current.len_utf8()..];
        } else if let Some(after) = rest.strip_prefix("&&") {
            tokens.push(Token::And);
            rest = after;
        } else if let Some(after) = rest.strip_prefix("||") {
            tokens.push(Token::Or);
            rest = after;
        } else if current == '!' || current == '(' || current == ')' {
            tokens.push(match current {
                '!' => Token::Not,
                '(' => Token::LParen,
                _ => Token::RParen,
            });
            rest = &rest[1..];
        } else if current.is_ascii_alphabetic() || current == '_' {
            // `/^[A-Za-z_][A-Za-z0-9_.-]*/`
            let len = rest
                .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-')))
                .unwrap_or(rest.len());
            tokens.push(Token::Id(rest[..len].to_owned()));
            rest = &rest[len..];
        } else {
            return None;
        }
    }
    Some(tokens)
}

struct WhenParser {
    tokens: Vec<Token>,
    index: usize,
}

impl WhenParser {
    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.index)
    }

    fn primary(&mut self, depth: usize) -> Option<When> {
        if depth > MAX_WHEN_EXPRESSION_DEPTH {
            return None;
        }
        match self.peek()?.clone() {
            Token::Id(name) => {
                self.index += 1;
                Some(When::Id(name))
            }
            Token::LParen => {
                self.index += 1;
                let node = self.or(depth + 1)?;
                if self.peek() != Some(&Token::RParen) {
                    return None;
                }
                self.index += 1;
                Some(node)
            }
            _ => None,
        }
    }

    fn unary(&mut self, depth: usize) -> Option<When> {
        let mut nots = 0;
        while self.peek() == Some(&Token::Not) {
            self.index += 1;
            nots += 1;
            if nots > MAX_WHEN_EXPRESSION_DEPTH {
                return None;
            }
        }
        let mut node = self.primary(depth)?;
        for _ in 0..nots {
            node = When::Not(Box::new(node));
        }
        Some(node)
    }

    fn and(&mut self, depth: usize) -> Option<When> {
        let mut left = self.unary(depth)?;
        while self.peek() == Some(&Token::And) {
            self.index += 1;
            let right = self.unary(depth)?;
            left = When::And(Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn or(&mut self, depth: usize) -> Option<When> {
        let mut left = self.and(depth)?;
        while self.peek() == Some(&Token::Or) {
            self.index += 1;
            let right = self.and(depth)?;
            left = When::Or(Box::new(left), Box::new(right));
        }
        Some(left)
    }
}

/// Upstream `parseKeybindingWhenExpression`: `!`, `&&`, `||` and parentheses over identifiers.
pub fn parse_when(expression: &str) -> Option<When> {
    let tokens = tokenize_when(expression)?;
    if tokens.is_empty() {
        return None;
    }
    let mut parser = WhenParser { tokens, index: 0 };
    let ast = parser.or(0)?;
    (parser.index == parser.tokens.len()).then_some(ast)
}

/// Upstream `evaluateWhenNode`.
pub fn eval_when(node: &When, cx: &Context) -> bool {
    match node {
        When::Id(name) => cx.flag(name),
        When::Not(inner) => !eval_when(inner, cx),
        When::And(left, right) => eval_when(left, cx) && eval_when(right, cx),
        When::Or(left, right) => eval_when(left, cx) || eval_when(right, cx),
    }
}

/// The Rune chord for a parsed shortcut: `cmd`/`meta` is the literal ⌘/logo key (`super`),
/// which on macOS is the same key as `mod`, as upstream's `metaKey`.
fn chord_for(shortcut: &Shortcut) -> Option<Chord> {
    let mut spec = String::new();
    for (on, name) in [
        (shortcut.mod_key, "mod"),
        (shortcut.meta, "super"),
        (shortcut.ctrl, "ctrl"),
        (shortcut.alt, "alt"),
        (shortcut.shift, "shift"),
    ] {
        if on {
            spec.push_str(name);
            spec.push('+');
        }
    }
    spec.push_str(match shortcut.key.as_str() {
        " " => "space",
        "+" => "plus",
        key => key,
    });
    Chord::parse(&spec).ok()
}

/// Upstream `compileResolvedKeybindingRule`: `None` when the key or the `when` clause does not
/// parse (or, here, names a key Rune has no chord for).
pub fn compile_rule(key: &str, command: &str, when: Option<&str>) -> Option<Rule> {
    let shortcut = parse_shortcut(key)?;
    let when = match when {
        Some(expression) => Some(parse_when(expression)?),
        None => None,
    };
    let chord = chord_for(&shortcut)?;
    Some(Rule {
        command: command.to_owned(),
        when,
        chord,
    })
}

/// Upstream `compileResolvedKeybindingsConfig`: drops rules that don't compile, keeps the last
/// [`MAX_KEYBINDINGS_COUNT`].
pub fn compile(config: &[(&str, &str, Option<&str>)]) -> Vec<Rule> {
    let mut rules: Vec<Rule> = config
        .iter()
        .filter_map(|(key, command, when)| compile_rule(key, command, *when))
        .collect();
    let excess = rules.len().saturating_sub(MAX_KEYBINDINGS_COUNT);
    rules.drain(..excess);
    rules
}

/// Upstream `DEFAULT_RESOLVED_KEYBINDINGS`, compiled once.
pub fn defaults() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(|| compile(DEFAULT_KEYBINDINGS))
}

/// Upstream `resolveShortcutCommand`: the last rule whose `when` holds and whose chord
/// `matches` the press.
pub fn resolve<'a>(
    rules: &'a [Rule],
    cx: &Context,
    matches: impl Fn(&Chord) -> bool,
) -> Option<&'a str> {
    rules
        .iter()
        .rev()
        .filter(|rule| rule.when.as_ref().is_none_or(|when| eval_when(when, cx)))
        .find(|rule| matches(&rule.chord))
        .map(|rule| rule.command.as_str())
}

#[cfg(test)]
#[path = "rules_tests.rs"]
mod tests;
