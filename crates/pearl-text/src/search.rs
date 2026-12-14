//! Finding words in a buffer, as character ranges both styles can draw. A
//! query is the shared shape a host reads no matter which editor is holding
//! the keys; the functions here match a needle literally, without a pattern.

use crate::Pattern;

/// What a typed query means: its literal words, or the shared lite dialect
/// when the hand wrote `\v` first. An invalid pattern matches nothing; it
/// never falls back to reading the meta characters literally, which would
/// move a caret to a place nobody asked for.
///
/// One shape, so a style does not have to grow its own matching dialect.
/// The prefix stays in the query text for the host to draw; only this type
/// strips it before matching.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Needle {
    Literal(Vec<char>),
    Pattern(Pattern),
    Invalid,
}

impl Needle {
    /// Read a query, opting into the lite dialect when it starts with `\v`.
    pub fn of(text: &str) -> Self {
        match text.strip_prefix("\\v") {
            Some(source) => match Pattern::compile(source) {
                Ok(pattern) => Self::Pattern(pattern),
                Err(_) => Self::Invalid,
            },
            None => Self::Literal(text.chars().collect()),
        }
    }

    /// Where the next match lives, as a character range.
    pub fn find(&self, chars: &[char], from: usize, backward: bool) -> Option<(usize, usize)> {
        match self {
            Self::Literal(needle) => find(chars, needle, from, backward),
            Self::Pattern(pattern) => pattern.find(chars, from, backward),
            Self::Invalid => None,
        }
    }

    /// Every non-overlapping match, left to right, for substitution.
    pub fn find_all(&self, chars: &[char]) -> Vec<(usize, usize)> {
        match self {
            Self::Literal(needle) => find_all(chars, needle),
            Self::Pattern(pattern) => pattern.find_all(chars),
            Self::Invalid => Vec::new(),
        }
    }
}

/// One query being typed, shared by the styles so a host reads one shape no
/// matter which editor is holding the keys. The prompt is what the style
/// calls itself (`/` in vim, `I-search: ` in emacs), including whatever
/// separator the style writes between the prompt and the query; the text is
/// what the hand has typed so far; the direction says which way the caret
/// will travel. A host draws `prompt` followed by `text`.
///
/// A substitution is a query with a second half: the replacement. The two
/// halves stay apart here, so a host can draw both without guessing at a
/// separator hidden in the text. A plain search has no replacement at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    prompt: &'static str,
    text: String,
    replacement: Option<String>,
    backward: bool,
}

impl Query {
    /// A fresh search, with nothing typed yet and no replacement half.
    pub fn new(prompt: &'static str, backward: bool) -> Self {
        Self {
            prompt,
            text: String::new(),
            replacement: None,
            backward,
        }
    }

    /// A fresh substitution: search and replacement are two halves the hand
    /// fills in turn.
    pub fn new_replace(prompt: &'static str, backward: bool) -> Self {
        Self {
            prompt,
            text: String::new(),
            replacement: Some(String::new()),
            backward,
        }
    }

    /// What the style calls its prompt, for the host to draw.
    pub fn prompt(&self) -> &'static str {
        self.prompt
    }

    /// The characters typed into the search half so far.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The replacement half, when this query is a substitution. A plain
    /// search answers `None`, even if replacement keys arrive.
    pub fn replacement(&self) -> Option<&str> {
        self.replacement.as_deref()
    }

    pub fn backward(&self) -> bool {
        self.backward
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Add one character to what is being searched for.
    pub fn push(&mut self, c: char) {
        self.text.push(c);
    }

    /// Take the last character back from the search, or nothing when empty.
    pub fn pop(&mut self) {
        self.text.pop();
    }

    /// Turn a find query into a substitution, with an empty second half.
    /// Calling this on a query that already has one leaves it alone.
    pub fn enable_replacement(&mut self) {
        if self.replacement.is_none() {
            self.replacement = Some(String::new());
        }
    }

    /// Add one character to the replacement half, when there is one.
    pub fn push_replacement(&mut self, c: char) {
        if let Some(replacement) = self.replacement.as_mut() {
            replacement.push(c);
        }
    }

    /// Take the last character back from the replacement half, when there is
    /// one.
    pub fn pop_replacement(&mut self) {
        if let Some(replacement) = self.replacement.as_mut() {
            replacement.pop();
        }
    }
}

/// Where the next match of `needle` lives in `chars`, as a character range.
/// A forward search starts at `from` and wraps to the beginning; a backward
/// one starts strictly before `from` and wraps to the end. An empty needle
/// matches nothing: a query the hand has not filled in must not move the
/// caret on every key.
pub fn find(
    chars: &[char],
    needle: &[char],
    from: usize,
    backward: bool,
) -> Option<(usize, usize)> {
    if needle.is_empty() || needle.len() > chars.len() {
        return None;
    }
    let at = |start: usize| {
        chars
            .get(start..start + needle.len())
            .is_some_and(|slice| slice == needle)
    };
    if backward {
        let from = from.min(chars.len());
        (0..from).rev().find(|&i| at(i))
    } else {
        let from = from.min(chars.len());
        (from..chars.len())
            .find(|&i| at(i))
            .or_else(|| (0..from).find(|&i| at(i)))
    }
    .map(|start| (start, start + needle.len()))
}

/// Every non-overlapping match of `needle` in `chars`, left to right, as
/// character ranges. Substitution uses this to rewrite a stretch from the
/// end, so writing one match cannot move the ranges still to come. An empty
/// needle matches nothing.
pub fn find_all(chars: &[char], needle: &[char]) -> Vec<(usize, usize)> {
    if needle.is_empty() || needle.len() > chars.len() {
        return Vec::new();
    }
    let mut found = Vec::new();
    let mut at = 0;
    while at + needle.len() <= chars.len() {
        if chars.get(at..at + needle.len()) == Some(needle) {
            found.push((at, at + needle.len()));
            at += needle.len();
        } else {
            at += 1;
        }
    }
    found
}
