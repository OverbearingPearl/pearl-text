//! The text being written, and where the writing is. A buffer is the whole
//! state of one draft: the characters, the caret, a live selection and the
//! edits that can still be taken back. It knows nothing about keys or screens.

/// How many edits a buffer remembers. A draft is a paragraph, not a file: a
/// hand that has taken back one line is not about to walk back thirty.
const UNDO_LIMIT: usize = 100;

/// The text being written, and where the writing is.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Buffer {
    text: String,
    caret: usize,
    /// Where a selection was planted, when one is live.
    mark: Option<usize>,
    /// States to come back to, oldest first.
    undo: Vec<(String, usize)>,
    /// States an undo put aside, newest last: what a redo would put back.
    redo: Vec<(String, usize)>,
}

impl Buffer {
    /// A buffer that starts from what is already there, with the caret at the
    /// end: rewriting a task begins wherever the old words ended.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let caret = text.chars().count();
        Self {
            text,
            caret,
            mark: None,
            undo: Vec::new(),
            redo: Vec::new(),
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn into_text(self) -> String {
        self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn caret(&self) -> usize {
        self.caret
    }

    /// Put the caret at `at`, clamped to the end, and lift the selection. For
    /// a host restoring a caret it kept; motions keep the mark, because a
    /// planted mark is a region the next motion extends.
    pub fn set_caret(&mut self, at: usize) {
        self.caret = at.min(self.len_chars());
        self.mark = None;
    }

    /// Whether the words have been broken into more than one line.
    pub fn has_break(&self) -> bool {
        self.text.contains('\n')
    }

    pub fn len_chars(&self) -> usize {
        self.text.chars().count()
    }

    fn chars(&self) -> Vec<char> {
        self.text.chars().collect()
    }

    fn byte_at(&self, caret: usize) -> usize {
        self.text
            .char_indices()
            .nth(caret)
            .map_or(self.text.len(), |(at, _)| at)
    }

    /// Keep the state an edit is about to leave behind.
    ///
    /// An edit made after an undo is the end of that undone line: the states
    /// waiting to be redone describe a draft that no longer exists, so they go
    /// with the edit that replaces them.
    fn remember(&mut self) {
        if self.undo.len() == UNDO_LIMIT {
            self.undo.remove(0);
        }
        self.undo.push((self.text.clone(), self.caret));
        self.redo.clear();
    }

    /// Put text at the caret, replacing the selection when one is live.
    pub fn insert(&mut self, piece: &str) {
        self.remember();
        let from = self.selection_start();
        let to = self.selection_end();
        let (a, b) = (self.byte_at(from), self.byte_at(to));
        self.text.replace_range(a..b, piece);
        self.caret = from + piece.chars().count();
        self.mark = None;
    }

    /// One break, at the caret.
    pub fn break_line(&mut self) {
        self.insert("\n");
    }

    /// Take back one character, or the selection when one is live.
    pub fn backspace(&mut self) {
        if self.drop_selection() {
            return;
        }
        if self.caret == 0 {
            return;
        }
        self.cut(self.caret - 1, self.caret);
    }

    /// Take out the character under the caret (`C-d`, `x`).
    pub fn delete(&mut self) {
        if self.drop_selection() {
            return;
        }
        if self.caret < self.len_chars() {
            self.cut(self.caret, self.caret + 1);
        }
    }

    /// Whether a live selection was cut. One answer, so every verb that
    /// replaces rather than edits asks the same question.
    fn drop_selection(&mut self) -> bool {
        match self.selection() {
            Some((from, to)) => {
                self.cut(from, to);
                true
            }
            None => false,
        }
    }

    /// Remove `from..to` and leave the caret at `from`.
    pub fn cut(&mut self, from: usize, to: usize) -> String {
        let (from, to) = (from.min(self.len_chars()), to.min(self.len_chars()));
        if from >= to {
            return String::new();
        }
        self.remember();
        let (a, b) = (self.byte_at(from), self.byte_at(to));
        let taken: String = self.text[a..b].to_string();
        self.text.replace_range(a..b, "");
        self.caret = from;
        self.mark = None;
        taken
    }

    /// Where the mark is, even when the selection is empty. A style that
    /// marks and then moves needs the anchor itself: an empty selection is a
    /// selection of one character to a hand that reads keys, and nothing at
    /// all to `selection`, which answers in ranges.
    pub fn mark(&self) -> Option<usize> {
        self.mark
    }

    /// The marked range, when one is live and not empty.
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.mark?;
        let (from, to) = (self.selection_start(), self.selection_end());
        (from != to).then_some((from, to))
    }

    fn selection_start(&self) -> usize {
        self.mark.map_or(self.caret, |m| m.min(self.caret))
    }

    fn selection_end(&self) -> usize {
        self.mark.map_or(self.caret, |m| m.max(self.caret))
    }

    /// Plant or lift the selection anchor (`C-Space`, vim's `v`).
    pub fn toggle_mark(&mut self) {
        self.mark = if self.mark.is_some() {
            None
        } else {
            Some(self.caret)
        };
    }

    /// Plant the anchor at a place that is not the caret.
    ///
    /// A style that marks by the line (vim's `V`) marks from the start of one
    /// line to the end of another, and the caret is at neither end while the
    /// mark is being moved: the surface draws what `selection` says, so the
    /// selection is what has to hold the whole lines.
    pub fn set_mark(&mut self, at: usize) {
        self.mark = Some(at.min(self.len_chars()));
    }

    pub fn clear_mark(&mut self) {
        self.mark = None;
    }

    pub fn has_mark(&self) -> bool {
        self.mark.is_some()
    }

    /// Take the last edit back, and keep it for a [`Buffer::redo`].
    pub fn undo(&mut self) {
        if let Some((text, caret)) = self.undo.pop() {
            let left = (std::mem::replace(&mut self.text, text), self.caret);
            self.redo.push(left);
            self.caret = caret.min(self.len_chars());
            self.mark = None;
        }
    }

    /// Put back the edit an undo took away, as many times as it was undone.
    ///
    /// Redo has no memory of its own: an edit after an undo clears the waiting
    /// states, so a redo after a fresh edit does nothing.
    pub fn redo(&mut self) {
        if let Some((text, caret)) = self.redo.pop() {
            let left = (std::mem::replace(&mut self.text, text), self.caret);
            self.undo.push(left);
            self.caret = caret.min(self.len_chars());
            self.mark = None;
        }
    }

    pub fn left(&mut self) {
        self.caret = self.caret.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.caret = (self.caret + 1).min(self.len_chars());
    }

    /// The line the caret is on, as `from..to` with `to` past its break.
    pub fn line_range(&self, at: usize) -> (usize, usize) {
        let chars = self.chars();
        let at = at.min(chars.len());
        let from = chars[..at]
            .iter()
            .rposition(|&c| c == '\n')
            .map_or(0, |i| i + 1);
        let to = chars[at..]
            .iter()
            .position(|&c| c == '\n')
            .map_or(chars.len(), |i| at + i + 1);
        (from, to)
    }

    fn line_start_at(&self, at: usize) -> usize {
        self.line_range(at).0
    }

    fn line_end_at(&self, at: usize) -> usize {
        let (_, to) = self.line_range(at);
        // The break belongs to the line, but a caret cannot stand past it.
        if to > 0 && self.chars().get(to - 1) == Some(&'\n') {
            to - 1
        } else {
            to
        }
    }

    pub fn line_start(&mut self) {
        self.caret = self.line_start_at(self.caret);
    }

    pub fn line_end(&mut self) {
        self.caret = self.line_end_at(self.caret);
    }

    /// Up one line, keeping the column where it can. This is a buffer's line,
    /// not the screen's: a wrapped paragraph is one line to the person who
    /// wrote it as one.
    pub fn up(&mut self) {
        let start = self.line_start_at(self.caret);
        if start == 0 {
            return;
        }
        let column = self.caret - start;
        let previous = self.line_start_at(start - 1);
        let end = start - 1;
        self.caret = (previous + column).min(end);
    }

    pub fn down(&mut self) {
        let start = self.line_start_at(self.caret);
        let (_, end) = self.line_range(self.caret);
        if end >= self.len_chars() {
            return;
        }
        let column = self.caret - start;
        let next = end;
        let next_end = self.line_end_at(next);
        self.caret = (next + column).min(next_end);
    }

    pub fn word_left(&mut self) {
        let chars = self.chars();
        let mut at = self.caret;
        while at > 0 && chars[at - 1].is_whitespace() {
            at -= 1;
        }
        while at > 0 && !chars[at - 1].is_whitespace() {
            at -= 1;
        }
        self.caret = at;
    }

    pub fn word_right(&mut self) {
        let chars = self.chars();
        let mut at = self.caret;
        while at < chars.len() && !chars[at].is_whitespace() {
            at += 1;
        }
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        self.caret = at;
    }

    /// Everything from the caret to the end of its line (`C-k`).
    pub fn kill_to_end(&mut self) -> String {
        let end = self.line_end_at(self.caret);
        if end == self.caret {
            // At the end of a line the break is what is left to take.
            self.cut(self.caret, (self.caret + 1).min(self.len_chars()))
        } else {
            self.cut(self.caret, end)
        }
    }

    /// Everything from the caret to its line's first character (`C-u`).
    pub fn kill_to_start(&mut self) -> String {
        let start = self.line_start_at(self.caret);
        self.cut(start, self.caret)
    }

    /// The word after the caret, breaks and spaces included up to its start
    /// (`M-d`), or the one before it (`M-Backspace`).
    pub fn kill_word(&mut self, forward: bool) -> String {
        let chars = self.chars();
        let mut at = self.caret;
        if forward {
            while at < chars.len() && chars[at].is_whitespace() && chars[at] != '\n' {
                at += 1;
            }
            while at < chars.len() && !chars[at].is_whitespace() {
                at += 1;
            }
            if at == self.caret {
                return String::new();
            }
            self.cut(self.caret, at)
        } else {
            while at > 0 && chars[at - 1].is_whitespace() && chars[at - 1] != '\n' {
                at -= 1;
            }
            while at > 0 && !chars[at - 1].is_whitespace() {
                at -= 1;
            }
            if at == self.caret {
                return String::new();
            }
            self.cut(at, self.caret)
        }
    }

    /// Swap the character before the caret with the one under it and step past
    /// both (`C-t`), the way emacs does in the middle of a line.
    pub fn transpose(&mut self) {
        let chars = self.chars();
        if chars.len() < 2 || self.caret == 0 {
            return;
        }
        let at = if self.caret >= chars.len() {
            chars.len() - 1
        } else {
            self.caret
        };
        let mut swapped = String::with_capacity(self.text.len());
        for (i, c) in chars.iter().enumerate() {
            if i + 1 == at {
                swapped.push(chars[at]);
            } else if i == at {
                swapped.push(chars[at - 1]);
            } else {
                swapped.push(*c);
            }
        }
        let caret = (at + 1).min(swapped.chars().count());
        self.undo.push((self.text.clone(), self.caret));
        self.text = swapped;
        self.caret = caret;
        self.mark = None;
    }

    /// Break the line at the caret and leave the caret before the break, which
    /// is what `C-o` is for: room above, without moving the words around.
    pub fn open_line(&mut self) {
        self.mark = None;
        self.undo.push((self.text.clone(), self.caret));
        let at = self.byte_at(self.caret);
        self.text.insert(at, '\n');
    }

    /// The words under the caret and up to the end of them (`M-w`).
    pub fn copy_word(&self) -> String {
        let chars = self.chars();
        let mut at = self.caret;
        while at < chars.len() && chars[at].is_whitespace() {
            at += 1;
        }
        let from = at;
        while at < chars.len() && !chars[at].is_whitespace() {
            at += 1;
        }
        chars[from..at].iter().collect()
    }

    /// The whole line the caret is on, break included where it has one.
    pub fn line_text(&self) -> String {
        let chars = self.chars();
        let (from, to) = self.line_range(self.caret);
        let to = if to > from && chars.get(to - 1) == Some(&'\n') {
            to - 1
        } else {
            to
        };
        chars[from..to].iter().collect()
    }

    pub fn first(&mut self) {
        self.caret = 0;
    }

    pub fn last(&mut self) {
        self.caret = self.len_chars();
    }
}
