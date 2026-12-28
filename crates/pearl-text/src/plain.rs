//! plain --- a text field that can ask a question without becoming a mode.
//!
//! The plain table answers the keys every terminal sends, plus the chords a
//! person expects of a field: undo, redo, select all, copy, cut, paste and a
//! find or replace question. Unlike the free [`plain_handle`], [`Plain`] owns
//! the question. A host keeps one beside the draft, reads [`Plain::query`] to
//! draw the prompt and hands each key to [`Plain::handle`].

use crate::{Buffer, Code, Command, Key, KeyMap, Needle, Outcome, Query, execute};

const FIND_PROMPT: &str = "Find: ";
const REPLACE_PROMPT: &str = "Replace: ";
const QUERY_LIMIT: usize = 32;

/// A plain field's keys, including the question it is asking.
///
/// The caret a question started from is kept so `Esc` can put the hand back.
/// Nothing here writes to the draft until a replacement is confirmed: a
/// search only moves the caret, and a cancelled question leaves the words
/// exactly as they were.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plain {
    query: Option<Query>,
    query_origin: usize,
    history: Vec<Query>,
    replacing: bool,
    in_replacement: bool,
    replace_spans: Vec<(usize, usize)>,
}

impl Default for Plain {
    fn default() -> Self {
        Self::new()
    }
}

impl Plain {
    /// A field with no question open.
    pub fn new() -> Self {
        Self {
            query: None,
            query_origin: 0,
            history: Vec::new(),
            replacing: false,
            in_replacement: false,
            replace_spans: Vec::new(),
        }
    }

    /// The question being typed or answered, for a host to draw.
    pub fn query(&self) -> Option<&Query> {
        self.query.as_ref()
    }

    /// Answer one key. The table says what a chord means; a question says
    /// what a character means until it is confirmed or cancelled.
    pub fn handle(
        &mut self,
        key: Key,
        buffer: &mut Buffer,
        map: &KeyMap,
        killed: &mut String,
    ) -> Outcome {
        if self.replacing {
            return self.replace_key(key, buffer);
        }
        if self.query.is_some() {
            return self.query_key(key, buffer);
        }
        match map.on(key) {
            Some(Command::Find) => {
                self.begin_query(buffer, false);
                Outcome::Handled
            }
            Some(Command::Replace) => {
                self.begin_query(buffer, true);
                Outcome::Handled
            }
            // A copy leaves the mark standing: the words are still selected
            // after `C-c`, and a following paste can replace them.
            Some(Command::CopySelection) => crate::dispatch::copy_selection(buffer, killed),
            // The verbs a field cannot carry out alone. `C-g` reaches here
            // only with no question open: inside one, `query_key` has already
            // claimed it as the cancel it has always been.
            Some(
                command @ (Command::Submit
                | Command::Leave
                | Command::Cancel
                | Command::ExternalEditor),
            ) => Outcome::Host(command),
            Some(command) => execute(command, buffer, killed).unwrap_or(Outcome::Ignored),
            None => {
                if let Code::Char(c) = key.code {
                    if !key.ctrl && !key.alt {
                        buffer.insert(&c.to_string());
                        return Outcome::Handled;
                    }
                }
                Outcome::Ignored
            }
        }
    }

    fn begin_query(&mut self, buffer: &mut Buffer, replace: bool) {
        self.query_origin = buffer.caret();
        self.in_replacement = false;
        let mut query = if replace {
            Query::new_replace(REPLACE_PROMPT, false)
        } else {
            Query::new(FIND_PROMPT, false)
        };
        // A second find starts where the last one left off, which is what a
        // field with no menu of its own owes the hand.
        if let Some(last) = self.history.last() {
            for c in last.text().chars() {
                query.push(c);
            }
            self.live_find(&query, buffer);
        }
        self.query = Some(query);
    }

    fn query_key(&mut self, key: Key, buffer: &mut Buffer) -> Outcome {
        if key.code == Code::Escape || (key.code == Code::Char('g') && key.ctrl) {
            self.cancel(buffer);
            return Outcome::Handled;
        }
        let mut query = self.query.take().expect("a question is open");
        match key.code {
            Code::Enter => {
                self.confirm(query, buffer);
                return Outcome::Handled;
            }
            Code::Tab => {
                if self.in_replacement {
                    self.in_replacement = false;
                } else if query.replacement().is_some() {
                    self.in_replacement = true;
                } else {
                    query.enable_replacement();
                    self.in_replacement = true;
                }
            }
            Code::Backspace => {
                if self.in_replacement {
                    query.pop_replacement();
                } else {
                    query.pop();
                }
            }
            Code::Char('f') if key.ctrl => {
                self.next_match(&query, buffer);
                self.query = Some(query);
                return Outcome::Handled;
            }
            Code::Char(c) if !key.ctrl && !key.alt => {
                if self.in_replacement {
                    query.push_replacement(c);
                } else {
                    query.push(c);
                }
            }
            _ => {
                self.query = Some(query);
                return Outcome::Ignored;
            }
        }
        if !self.in_replacement && query.replacement().is_none() {
            self.live_find(&query, buffer);
        }
        self.query = Some(query);
        Outcome::Handled
    }

    fn confirm(&mut self, query: Query, buffer: &mut Buffer) {
        if !query.text().is_empty() && self.history.last() != Some(&query) {
            self.history.push(query.clone());
            if self.history.len() > QUERY_LIMIT {
                self.history.remove(0);
            }
        }
        if query.replacement().is_none() {
            self.query = Some(query);
            return;
        }
        let chars: Vec<char> = buffer.text().chars().collect();
        self.replace_spans = Needle::of(query.text()).find_all(&chars);
        if let Some(&(from, _)) = self.replace_spans.first() {
            buffer.set_caret(from);
            self.replacing = true;
        }
        self.query = Some(query);
    }

    fn cancel(&mut self, buffer: &mut Buffer) {
        buffer.set_caret(self.query_origin);
        self.finish();
    }

    fn finish(&mut self) {
        self.query = None;
        self.replacing = false;
        self.in_replacement = false;
        self.replace_spans.clear();
    }

    fn live_find(&self, query: &Query, buffer: &mut Buffer) {
        if query.text().is_empty() {
            buffer.set_caret(self.query_origin);
            return;
        }
        let chars: Vec<char> = buffer.text().chars().collect();
        if let Some((from, _)) = Needle::of(query.text()).find(&chars, self.query_origin, false) {
            buffer.set_caret(from);
        }
    }

    fn next_match(&self, query: &Query, buffer: &mut Buffer) {
        if query.text().is_empty() {
            return;
        }
        let chars: Vec<char> = buffer.text().chars().collect();
        let from = (buffer.caret() + 1).min(chars.len());
        if let Some((at, _)) = Needle::of(query.text()).find(&chars, from, false) {
            buffer.set_caret(at);
        }
    }

    fn replace_key(&mut self, key: Key, buffer: &mut Buffer) -> Outcome {
        let replacement = self
            .query
            .as_ref()
            .and_then(Query::replacement)
            .unwrap_or("")
            .to_string();
        match key.code {
            Code::Char('y' | 'Y') => {
                if let Some((from, to)) = self.replace_spans.first().copied() {
                    let delta = replacement.chars().count() as isize - (to - from) as isize;
                    self.replace_one(buffer, from, to, &replacement);
                    for span in self.replace_spans.iter_mut().skip(1) {
                        *span = (shift(span.0, delta), shift(span.1, delta));
                    }
                    self.replace_spans.remove(0);
                    self.stand_on_next(buffer);
                }
            }
            Code::Char('!') => {
                for &(from, to) in self.replace_spans.iter().rev() {
                    self.replace_one(buffer, from, to, &replacement);
                }
                self.replace_spans.clear();
            }
            Code::Char('n' | 'N') => {
                self.replace_spans.remove(0);
                self.stand_on_next(buffer);
            }
            Code::Escape | Code::Char('q' | 'Q') => {
                self.finish();
            }
            Code::Char('g') if key.ctrl => {
                self.cancel(buffer);
            }
            _ => return Outcome::Ignored,
        }
        if self.replace_spans.is_empty() {
            self.finish();
        }
        Outcome::Handled
    }

    fn replace_one(&self, buffer: &mut Buffer, from: usize, to: usize, words: &str) {
        buffer.set_caret(to);
        buffer.set_mark(from);
        buffer.insert(words);
    }

    fn stand_on_next(&self, buffer: &mut Buffer) {
        if let Some(&(from, _)) = self.replace_spans.first() {
            buffer.set_caret(from);
        }
    }
}

fn shift(at: usize, by: isize) -> usize {
    if by >= 0 {
        at + by as usize
    } else {
        at.saturating_sub(by.unsigned_abs())
    }
}
