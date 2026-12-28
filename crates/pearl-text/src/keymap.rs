//! The table that turns a key into a meaning, and the help a host prints for
//! it. A table is data a host builds and rebinds; it owns no buffer and runs
//! no command.

use crate::{Code, Command, Key};

/// One key, one meaning. The host builds the table (or takes an editor's
/// default) and may rebind any entry, including the ones only it can carry
/// out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KeyMap {
    table: Vec<(Key, Command)>,
}

/// What a terminal can tell apart. A terminal that says nothing speaks the
/// plain encoding, where Enter, Tab, Escape and a few control chords arrive as
/// one key; one that answers the keyboard protocol can send a distinct code for
/// each of them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Encoding {
    Plain,
    Enhanced,
}

/// A binding the terminal will never deliver as written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Unreachable {
    pub key: Key,
    /// What the terminal sends instead, in words a human can read.
    pub why: &'static str,
}

/// The chords a terminal folds into another key when it speaks the plain
/// encoding.
fn folded(character: char) -> Option<&'static str> {
    Some(match character {
        'i' => "arrives as Tab",
        'm' => "arrives as \u{23ce}",
        'j' => "arrives as \u{23ce}, like C-m",
        'h' => "arrives as \u{232b}",
        '[' => "arrives as \u{241b}",
        '@' => "arrives as NUL, like C-Space",
        ' ' => "arrives as NUL, like C-@",
        '\u{7f}' | '?' => "arrives as \u{232b}",
        _ => return None,
    })
}

impl KeyMap {
    pub fn new() -> Self {
        Self { table: Vec::new() }
    }

    /// Bind a key. A later binding of the same key wins, so a host can start
    /// from an editor's table and replace one entry without knowing the rest.
    pub fn bind(mut self, key: Key, command: Command) -> Self {
        self.table.retain(|(bound, _)| *bound != key);
        self.table.insert(0, (key, command));
        self
    }

    /// The bindings this table carries that the terminal cannot deliver as
    /// written, with the reason. A host asks before it prints a key: a hint
    /// naming a chord the terminal folds is a promise the keys cannot keep.
    pub fn unreachable(&self, encoding: Encoding) -> Vec<Unreachable> {
        let mut found: Vec<Unreachable> = Vec::new();
        for (key, _) in &self.table {
            let why = match encoding {
                Encoding::Plain => {
                    if key.ctrl {
                        match key.code {
                            Code::Char(character) => folded(character),
                            _ => None,
                        }
                        .or_else(|| {
                            key.alt.then_some(
                                "a terminal cannot tell this from the same key without Alt",
                            )
                        })
                    } else if key.shift && matches!(key.code, Code::Char(_)) {
                        Some("a terminal sends the character, not the shift")
                    } else {
                        None
                    }
                }
                Encoding::Enhanced => match (key.ctrl, key.code) {
                    (true, Code::Char('@')) => Some("arrives as NUL, like C-Space"),
                    _ => None,
                },
            };
            if let Some(why) = why {
                if !found.iter().any(|seen| seen.key == *key) {
                    found.push(Unreachable { key: *key, why });
                }
            }
        }
        found
    }

    /// What this key means, or `None` when the table has nothing to say --
    /// which is how a printable character becomes text.
    pub fn on(&self, key: Key) -> Option<Command> {
        self.table
            .iter()
            .find(|(bound, _)| *bound == key)
            .map(|(_, command)| *command)
    }

    /// Every binding, in the order they are consulted. For a host that wants
    /// to print what an editor answers.
    pub fn entries(&self) -> impl Iterator<Item = (Key, Command)> + '_ {
        self.table.iter().copied()
    }
}

/// The table a field with no modal editor behind it answers: the keys every
/// terminal sends, plus the chords a person expects of a plain text field.
/// A find or a replace opens a question, not a mode the buffer knows about;
/// [`Plain`](crate::Plain) owns that state.
pub fn plain() -> KeyMap {
    let mut map = KeyMap::new();
    for (key, command) in [
        (Key::new(Code::Backspace), Command::Backspace),
        (Key::new(Code::Delete), Command::Delete),
        (Key::new(Code::Left), Command::Left),
        (Key::new(Code::Right), Command::Right),
        (Key::new(Code::Up), Command::Up),
        (Key::new(Code::Down), Command::Down),
        (Key::new(Code::Home), Command::LineStart),
        (Key::new(Code::End), Command::LineEnd),
        (Key::escape(), Command::Cancel),
        (Key::ch('z').ctrl(), Command::Undo),
        (Key::ch('y').ctrl(), Command::Redo),
        (Key::ch('a').ctrl(), Command::SelectAll),
        (Key::ch('c').ctrl(), Command::CopySelection),
        (Key::ch('x').ctrl(), Command::KillSelection),
        (Key::ch('v').ctrl(), Command::Yank),
        (Key::ch(' ').ctrl(), Command::Mark),
        (Key::ch('k').ctrl(), Command::KillToLineEnd),
        (Key::ch('w').ctrl(), Command::KillWordBackward),
        (Key::ch('f').ctrl(), Command::Find),
        // The one chord a plain field needs a host for: a terminal and a
        // process are the host's, so the key is named here and carried out
        // there. Inside a question C-g still means what it always did.
        (Key::ch('g').ctrl(), Command::ExternalEditor),
        // Some terminals fold C-h into Backspace; C-r is the other door to
        // the same question. Neither steals a key the field already used.
        (Key::ch('h').ctrl(), Command::Replace),
        (Key::ch('r').ctrl(), Command::Replace),
    ] {
        map = map.bind(key, command);
    }
    map
}

/// The keys every style shares, and the ones a plain terminal answers. They are
/// this crate's own document: a host decides whether to print them, and where.
pub fn help() -> Vec<(&'static str, &'static str)> {
    vec![
        ("\u{21e6}|\u{21e8}", "the caret, one character at a time"),
        ("\u{21e7}|\u{21e9}", "one line up and down"),
        ("Home|End", "the start and the end of the line"),
        ("\u{232b}|Del", "erase behind and ahead of the caret"),
        ("\u{23ce}", "hand the words in"),
        ("S-\u{23ce}|M-\u{23ce}", "break the line"),
        ("Tab|\u{241b}", "leave the words, and put them down"),
    ]
}

/// Every key a plain field answers, shared rows first and its own chords
/// after. A host that offers F1 draws this; [`help`] stays the smaller table
/// of keys every style shares. The question's keys are described on the rows
/// that open it rather than listed twice, the way a vim `/` row names what
/// Enter and Esc do inside the question.
pub fn plain_help() -> Vec<(&'static str, &'static str)> {
    let mut rows = help();
    rows.extend([
        ("C-z|C-y", "undo the last edit, and put it back"),
        ("C-a", "select every word in the draft"),
        ("C-SPC", "mark or lift the start of a selection"),
        ("C-c|C-x|C-v", "copy, cut and paste the marked words"),
        ("C-k|C-w", "kill to the end of the line, or the word behind"),
        (
            "C-g",
            "edit the draft in the system editor; a host runs $VISUAL or $EDITOR",
        ),
        (
            "C-f",
            "find; each letter narrows it, C-f steps on, \u{23ce} confirms, \u{241b} or C-g puts the caret back",
        ),
        (
            "C-r",
            "replace; C-h too where it is not folded into Backspace; \u{23ce} walks matches with y/n/!/q",
        ),
        (
            "Tab",
            "in a question, trade the find and replacement halves",
        ),
        (
            "\\v",
            "start a question with \\v to use the shared lite pattern",
        ),
    ]);
    rows
}
