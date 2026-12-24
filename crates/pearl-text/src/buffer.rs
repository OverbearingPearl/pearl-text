//! The text being written, and where the writing is. A buffer is the whole
//! state of one draft: the characters, the caret, a live selection and the
//! edits that can still be taken back. It knows nothing about keys or screens.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::ops::Range;
use std::rc::Rc;

/// How many edits a buffer remembers. Grouped commands count as one, so a
/// paragraph's worth of typing and several rewrites fit well inside this.
const UNDO_LIMIT: usize = 1000;

/// Replace a byte range with the words that used to be there.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    bytes: Range<usize>,
    words: String,
}

impl Change {
    fn apply(&self, text: &mut String) {
        text.replace_range(self.bytes.clone(), &self.words);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Edit {
    /// Applied last to first. Normally just one change.
    changes: Vec<Change>,
    caret: usize,
    caret_byte: usize,
    len_chars: usize,
}

type History = VecDeque<Edit>;

/// The text being written, and where the writing is.
#[derive(Debug, Clone)]
pub struct Buffer {
    text: String,
    len_chars: usize,
    caret: usize,
    /// UTF-8 boundary of the caret, so local edits need no prefix scan.
    caret_byte: usize,
    /// Byte offset of every character, with the text length as the final
    /// sentinel. Replacing a char costs one splice, and lookups are O(1).
    char_bytes: Vec<usize>,
    /// The characters of the text, rebuilt only when the revision changes.
    /// Readers share one snapshot instead of converting the draft each time.
    chars_cache: RefCell<(u64, Rc<Vec<char>>)>,
    /// Where a selection was planted, when one is live.
    mark: Option<usize>,
    undo: History,
    redo: History,
    /// Changes every time the words change, so an editor can tell whether a
    /// key wrote without cloning the whole draft to compare it.
    revision: u64,
    /// How many `begin_group` calls are open, and whether the open group has
    /// written its first change yet.
    group_depth: usize,
    group_joined: bool,
}

impl PartialEq for Buffer {
    fn eq(&self, other: &Self) -> bool {
        self.text == other.text
            && self.caret == other.caret
            && self.mark == other.mark
            && self.same_history(&self.undo, &other.undo)
            && self.same_history(&self.redo, &other.redo)
    }
}

impl Default for Buffer {
    fn default() -> Self {
        Self::new("")
    }
}

impl Eq for Buffer {}

fn char_offsets(text: &str) -> Vec<usize> {
    text.char_indices()
        .map(|(byte, _)| byte)
        .chain(std::iter::once(text.len()))
        .collect()
}

/// What a word is made of, as far as the caret is concerned. Letters and
/// digits cluster into one word and punctuation is a word of its own, which
/// is what a space-separated script needs. A script written without spaces
/// gets no such help from the text: see [`Class::Han`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Class {
    Space,
    Punct,
    /// A character from a script that does not put spaces between its words.
    /// There is no dictionary here, so a run of these is not one word and
    /// guessing where the words end would be wrong far more often than it
    /// was right: each character is a word, and the person presses the key
    /// once per character.
    Han,
    Word,
}

fn class_of(c: char) -> Class {
    if c.is_whitespace() {
        Class::Space
    } else if is_han(c) {
        Class::Han
    } else if c.is_alphanumeric() || c == '_' {
        Class::Word
    } else {
        Class::Punct
    }
}

/// Whether a character belongs to a script written without spaces between
/// its words: the ideographs of Chinese and Japanese, and the kana around
/// them. Hangul is left out on purpose -- Korean puts spaces between its
/// words, so a run of it is already one word. Thai and the other scripts of
/// the family are not here yet.
fn is_han(c: char) -> bool {
    matches!(
        c as u32,
        0x3040..=0x30FF     // hiragana and katakana
            | 0x3400..=0x4DBF   // ideographs, extension A
            | 0x4E00..=0x9FFF   // ideographs
            | 0xF900..=0xFAFF   // compatibility ideographs
            | 0x20000..=0x2A6DF // extension B
            | 0x2A700..=0x2EBEF // extensions C through F
            | 0x2F800..=0x2FA1F // compatibility supplement
            | 0x30000..=0x3134F // extension G
    )
}

/// The start of the word before `at`, spaces left where they are. A Han
/// character is a word of one.
fn take_backward(chars: &[char], at: usize) -> usize {
    if at == 0 || class_of(chars[at - 1]) == Class::Space {
        return at;
    }
    let class = class_of(chars[at - 1]);
    if class == Class::Han {
        return at - 1;
    }
    let mut from = at - 1;
    while from > 0 && class_of(chars[from - 1]) == class {
        from -= 1;
    }
    from
}

/// The end of the word starting at `at`, spaces left where they are. A Han
/// character is a word of one.
fn take_forward(chars: &[char], at: usize) -> usize {
    if at >= chars.len() || class_of(chars[at]) == Class::Space {
        return at;
    }
    let class = class_of(chars[at]);
    let mut to = at + 1;
    if class != Class::Han {
        while to < chars.len() && class_of(chars[to]) == class {
            to += 1;
        }
    }
    to
}

/// Where `M-b` lands: over the spaces before the caret, then back over one
/// word.
fn word_start(chars: &[char], caret: usize) -> usize {
    let mut at = caret.min(chars.len());
    while at > 0 && class_of(chars[at - 1]) == Class::Space {
        at -= 1;
    }
    take_backward(chars, at)
}

/// Where `M-f` lands: over one word and then the spaces behind it.
fn word_end(chars: &[char], caret: usize) -> usize {
    let mut at = caret.min(chars.len());
    at = take_forward(chars, at);
    while at < chars.len() && class_of(chars[at]) == Class::Space {
        at += 1;
    }
    at
}

/// Spaces skipped forward when killing, with a break left for `C-k` to take.
fn skip_spaces_forward(chars: &[char], mut at: usize) -> usize {
    while at < chars.len() && class_of(chars[at]) == Class::Space && chars[at] != '\n' {
        at += 1;
    }
    at
}

/// The same going back, again stopping at a break.
fn skip_spaces_backward(chars: &[char], mut at: usize) -> usize {
    while at > 0 && class_of(chars[at - 1]) == Class::Space && chars[at - 1] != '\n' {
        at -= 1;
    }
    at
}

impl Buffer {
    // Different replacements can lead through exactly the same drafts.
    fn same_history(&self, left: &History, right: &History) -> bool {
        if left.len() != right.len() {
            return false;
        }
        if left == right {
            return true;
        }
        let mut a = self.text.clone();
        let mut b = self.text.clone();
        left.iter().zip(right).rev().all(|(x, y)| {
            for change in x.changes.iter().rev() {
                change.apply(&mut a);
            }
            for change in y.changes.iter().rev() {
                change.apply(&mut b);
            }
            x.caret == y.caret && a == b
        })
    }

    /// A buffer that starts from what is already there, with the caret at the
    /// end: rewriting a task begins wherever the old words ended.
    pub fn new(text: impl Into<String>) -> Self {
        let text = text.into();
        let caret = text.chars().count();
        let char_bytes = char_offsets(&text);
        Self {
            caret_byte: text.len(),
            len_chars: caret,
            char_bytes,
            chars_cache: RefCell::new((u64::MAX, Rc::new(Vec::new()))),
            text,
            caret,
            mark: None,
            undo: History::new(),
            redo: History::new(),
            revision: 0,
            group_depth: 0,
            group_joined: false,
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
        self.move_to(at.min(self.len_chars()));
        self.mark = None;
    }

    /// Whether the words have been broken into more than one line.
    pub fn has_break(&self) -> bool {
        self.text.contains('\n')
    }

    pub fn len_chars(&self) -> usize {
        self.len_chars
    }

    /// The characters of the draft, shared from a snapshot that is rebuilt
    /// only when the revision changes. Readers clone the handle, not the chars.
    pub fn chars_snapshot(&self) -> Rc<Vec<char>> {
        {
            let cache = self.chars_cache.borrow();
            if cache.0 == self.revision {
                return Rc::clone(&cache.1);
            }
        }
        let chars = Rc::new(self.text.chars().collect::<Vec<char>>());
        *self.chars_cache.borrow_mut() = (self.revision, Rc::clone(&chars));
        chars
    }

    /// A counter that changes whenever the words change. Two readings that
    /// differ mean an edit happened between them, even when the new words
    /// have the same length as the old ones.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Begin an undo group. Every edit until the matching [`Buffer::end_group`]
    /// becomes one step of the undo history, with the caret of the first
    /// change. Groups nest; the outermost close commits the step.
    pub fn begin_group(&mut self) {
        if self.group_depth == 0 {
            self.group_joined = false;
        }
        self.group_depth += 1;
    }

    /// Close an undo group begun by [`Buffer::begin_group`]. Extra closes are
    /// harmless, so a command that undoes its own group can still finish.
    pub fn end_group(&mut self) {
        if self.group_depth > 0 {
            self.group_depth -= 1;
        }
        if self.group_depth == 0 {
            self.group_joined = false;
        }
    }

    fn chars(&self) -> Vec<char> {
        self.text.chars().collect()
    }

    fn byte_at(&self, caret: usize) -> usize {
        self.char_bytes[caret.min(self.len_chars)]
    }

    fn move_to(&mut self, at: usize) {
        self.caret_byte = self.byte_at(at);
        self.caret = at;
    }

    fn remember(&mut self, bytes: Range<usize>, piece: &str) {
        self.revision = self.revision.wrapping_add(1);
        let change = Change {
            bytes: bytes.start..bytes.start + piece.len(),
            words: self.text[bytes].to_owned(),
        };
        // Open-line and transpose leave redo alive. It must first back out
        // those edits to reach the text its byte ranges refer to.
        if let Some(waiting) = self.redo.back_mut() {
            waiting.changes.push(change.clone());
        }
        if self.group_depth > 0 && self.group_joined {
            if let Some(edit) = self.undo.back_mut() {
                edit.changes.push(change);
                return;
            }
        }
        if self.undo.len() == UNDO_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back(Edit {
            changes: vec![change],
            caret: self.caret,
            caret_byte: self.caret_byte,
            len_chars: self.len_chars,
        });
        if self.group_depth > 0 {
            self.group_joined = true;
        }
    }

    /// Put text at the caret, replacing the selection when one is live.
    pub fn insert(&mut self, piece: &str) {
        self.replace(self.selection_start(), self.selection_end(), piece);
    }

    fn replace(&mut self, from: usize, to: usize, piece: &str) {
        let bytes = self.byte_at(from)..self.byte_at(to);
        self.replace_range(from..to, bytes, piece);
    }

    fn replace_range(&mut self, chars: Range<usize>, bytes: Range<usize>, piece: &str) {
        self.redo.clear();
        self.remember(bytes.clone(), piece);
        let inserted = piece.chars().count();
        let delta = piece.len() as isize - (bytes.end - bytes.start) as isize;
        if inserted == 0 {
            self.char_bytes
                .splice(chars.start..chars.end, std::iter::empty::<usize>());
        } else if inserted == 1 {
            self.char_bytes
                .splice(chars.start..chars.end, std::iter::once(bytes.start));
        } else {
            let piece_offsets: Vec<usize> = piece
                .char_indices()
                .map(|(offset, _)| bytes.start + offset)
                .collect();
            self.char_bytes
                .splice(chars.start..chars.end, piece_offsets);
        }
        let tail = chars.start + inserted;
        for pos in &mut self.char_bytes[tail..] {
            *pos = (*pos as isize + delta) as usize;
        }
        self.caret_byte = bytes.start + piece.len();
        self.text.replace_range(bytes, piece);
        self.len_chars = self.len_chars - chars.len() + inserted;
        self.caret = chars.start + inserted;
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
        self.replace(self.caret - 1, self.caret, "");
    }

    /// Take out the character under the caret (`C-d`, `x`).
    pub fn delete(&mut self) {
        if self.drop_selection() {
            return;
        }
        if self.caret < self.len_chars() {
            self.replace(self.caret, self.caret + 1, "");
        }
    }

    /// Whether a live selection was cut. One answer, so every verb that
    /// replaces rather than edits asks the same question.
    fn drop_selection(&mut self) -> bool {
        match self.selection() {
            Some((from, to)) => {
                self.replace(from, to, "");
                true
            }
            None => false,
        }
    }

    /// Copy straight into the host's string, reusing its allocation.
    pub(crate) fn copy_selection(&self, killed: &mut String) -> bool {
        let Some((from, to)) = self.selection() else {
            return false;
        };
        killed.clear();
        killed.push_str(&self.text[self.byte_at(from)..self.byte_at(to)]);
        true
    }

    pub(crate) fn paste(&mut self, words: &str) {
        let Some((from, to)) = self.selection() else {
            self.insert(words);
            return;
        };
        let bytes = self.byte_at(from)..self.byte_at(to);
        // Pasting a copy over itself finishes the selection, not an edit.
        if &self.text[bytes.clone()] == words {
            self.caret = to;
            self.caret_byte = bytes.end;
            self.clear_mark();
        } else {
            self.replace_range(from..to, bytes, words);
        }
    }

    /// Remove `from..to` and leave the caret at `from`.
    pub fn cut(&mut self, from: usize, to: usize) -> String {
        let mut taken = String::new();
        self.cut_into(from, to, &mut taken);
        taken
    }

    pub(crate) fn cut_into(&mut self, from: usize, to: usize, taken: &mut String) {
        let (from, to) = (from.min(self.len_chars()), to.min(self.len_chars()));
        if from >= to {
            return;
        }
        let bytes = self.byte_at(from)..self.byte_at(to);
        taken.clear();
        taken.push_str(&self.text[bytes.clone()]);
        self.replace_range(from..to, bytes, "");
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
        self.group_depth = 0;
        self.group_joined = false;
        if let Some(edit) = self.undo.pop_back() {
            let inverse = self.replay(edit);
            self.redo.push_back(inverse);
        }
    }

    /// Put back the edit an undo took away, as many times as it was undone.
    pub fn redo(&mut self) {
        self.group_depth = 0;
        self.group_joined = false;
        if let Some(edit) = self.redo.pop_back() {
            let inverse = self.replay(edit);
            self.undo.push_back(inverse);
        }
    }

    /// The opposite trip returns to where the caret is now, even if it
    /// moved since the edit. Neither trip brings a selection back.
    fn replay(&mut self, mut edit: Edit) -> Edit {
        self.revision = self.revision.wrapping_add(1);
        edit.changes.reverse();
        for change in &mut edit.changes {
            let words = self.text[change.bytes.clone()].to_owned();
            change.apply(&mut self.text);
            change.bytes.end = change.bytes.start + change.words.len();
            change.words = words;
        }
        std::mem::swap(&mut self.caret, &mut edit.caret);
        std::mem::swap(&mut self.caret_byte, &mut edit.caret_byte);
        std::mem::swap(&mut self.len_chars, &mut edit.len_chars);
        self.char_bytes = char_offsets(&self.text);
        self.mark = None;
        edit
    }

    pub fn left(&mut self) {
        self.move_to(self.caret.saturating_sub(1));
    }

    pub fn right(&mut self) {
        self.move_to((self.caret + 1).min(self.len_chars()));
    }

    /// The line the caret is on, as `from..to` with `to` past its break.
    pub fn line_range(&self, at: usize) -> (usize, usize) {
        let at = at.min(self.len_chars());
        let end = self.line_end_at(at);
        (self.line_start_at(at), (end + 1).min(self.len_chars()))
    }

    fn line_start_at(&self, at: usize) -> usize {
        let prefix = &self.text[..self.byte_at(at)];
        let start = prefix.rfind('\n').map_or(0, |i| i + 1);
        at - prefix[start..].chars().count()
    }

    fn line_end_at(&self, at: usize) -> usize {
        let tail = &self.text[self.byte_at(at)..];
        tail.find('\n')
            .map_or(self.len_chars(), |i| at + tail[..i].chars().count())
    }

    pub fn line_start(&mut self) {
        self.move_to(self.line_start_at(self.caret));
    }

    pub fn line_end(&mut self) {
        self.move_to(self.line_end_at(self.caret));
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
        self.move_to((previous + column).min(end));
    }

    pub fn down(&mut self) {
        let start = self.line_start_at(self.caret);
        let end = self.line_end_at(self.caret);
        if end == self.len_chars() {
            return;
        }
        let column = self.caret - start;
        let next = end + 1;
        let next_end = self.line_end_at(next);
        self.move_to((next + column).min(next_end));
    }

    /// Back to the start of the word behind the caret (`M-b`).
    pub fn word_left(&mut self) {
        let chars = self.chars_snapshot();
        let at = word_start(&chars, self.caret);
        self.move_to(at);
    }

    /// Forward to the end of the word under or after the caret (`M-f`), and
    /// over the spaces behind it.
    pub fn word_right(&mut self) {
        let chars = self.chars_snapshot();
        let at = word_end(&chars, self.caret);
        self.move_to(at);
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
        let chars = self.chars_snapshot();
        if forward {
            let from = skip_spaces_forward(&chars, self.caret);
            let at = take_forward(&chars, from);
            if at == self.caret {
                return String::new();
            }
            self.cut(self.caret, at)
        } else {
            let back = skip_spaces_backward(&chars, self.caret);
            let from = take_backward(&chars, back);
            if from == self.caret {
                return String::new();
            }
            self.cut(from, self.caret)
        }
    }

    /// Swap the character before the caret with the one under it and step past
    /// both (`C-t`), the way emacs does in the middle of a line.
    pub fn transpose(&mut self) {
        if self.len_chars < 2 || self.caret == 0 {
            return;
        }
        let end = (self.caret + 1).min(self.len_chars);
        let bytes = self.byte_at(end - 2)..self.byte_at(end);
        let swapped: String = self.text[bytes.clone()].chars().rev().collect();
        self.remember(bytes.clone(), &swapped);
        self.caret = end;
        self.caret_byte = bytes.end;
        self.text.replace_range(bytes, &swapped);
        self.char_bytes = char_offsets(&self.text);
        self.mark = None;
    }

    /// Break the line at the caret and leave the caret before the break, which
    /// is what `C-o` is for: room above, without moving the words around.
    pub fn open_line(&mut self) {
        self.mark = None;
        self.remember(self.caret_byte..self.caret_byte, "\n");
        self.text.insert(self.caret_byte, '\n');
        self.char_bytes.insert(self.caret, self.caret_byte);
        for pos in &mut self.char_bytes[self.caret + 1..] {
            *pos += 1;
        }
        self.len_chars += 1;
    }

    /// The word under the caret and up to the end of it (`M-w`).
    pub fn copy_word(&self) -> String {
        let chars = self.chars_snapshot();
        let from = skip_spaces_forward(&chars, self.caret);
        let to = take_forward(&chars, from);
        chars[from..to].iter().collect()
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
        self.caret_byte = 0;
    }

    pub fn last(&mut self) {
        self.move_to(self.len_chars());
    }
}
