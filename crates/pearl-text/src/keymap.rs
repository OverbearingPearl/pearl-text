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

/// The table a buffer with no editor behind it answers: the keys every
/// terminal sends, and nothing that would need a mode.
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
