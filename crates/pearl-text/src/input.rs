//! What was pressed, what it means, and what an editor did about it.
//!
//! These are the words a host and a style exchange: [`Key`] is the physical
//! chord, [`Command`] is its meaning, and [`Outcome`] is the answer. None of
//! them names a terminal, so a host owns the translation into them.

/// A key, as far as an editor cares.
///
/// Deliberately its own type rather than the terminal library's: a crate that
/// names `crossterm` in its public API is a crate whose users upgrade when
/// `crossterm` does. A host writes one `From` impl and owns the difference.
///
/// Build one with [`Key::new`] or [`Key::ch`] and the modifier methods: a
/// terminal that reports a key this crate has not met yet (a hyper modifier, a
/// key kind) is a new field, and the fields are read rather than written so
/// that adding one is not a break.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Key {
    pub code: Code,
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

/// Which key it was, ignoring the modifiers.
///
/// A terminal invents keys: this list grows, and a host that matches it writes
/// a `_` arm for the ones it does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Code {
    Char(char),
    Backspace,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    Enter,
    Tab,
    Escape,
    /// A key no editor has an opinion about (a function key, a paste burst):
    /// it reaches the host unclaimed.
    Other,
}

impl Key {
    /// A key with no modifiers held.
    pub const fn new(code: Code) -> Self {
        Self {
            code,
            shift: false,
            ctrl: false,
            alt: false,
        }
    }

    /// A character typed as it is.
    pub const fn ch(c: char) -> Self {
        Self::new(Code::Char(c))
    }

    pub const fn ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    pub const fn alt(mut self) -> Self {
        self.alt = true;
        self
    }

    pub const fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// The key for a typed character, as an editor would receive it: a plain
    /// letter, or a letter held with a modifier.
    pub const fn typed(c: char, ctrl: bool, alt: bool) -> Self {
        Self {
            code: Code::Char(c),
            shift: false,
            ctrl,
            alt,
        }
    }
}

impl Key {
    /// `⏎`, the key a form is handed in with.
    pub const fn enter() -> Self {
        Self::new(Code::Enter)
    }

    /// `⇧⏎`, a break in the words rather than the end of them.
    pub const fn shift_enter() -> Self {
        Self::enter().shift()
    }

    pub const fn tab() -> Self {
        Self::new(Code::Tab)
    }

    pub const fn escape() -> Self {
        Self::new(Code::Escape)
    }
}

/// What a key means, once a table has said so.
///
/// Every key an editor answers is one of these, including the ones only the
/// host can carry out ([`Command::Submit`], [`Command::Leave`],
/// [`Command::Cancel`]): a host that wants `⏎` to hand a task in, and not to
/// break a line, rebinds one entry and nothing else.
///
/// This is the vocabulary, so it is the list that grows: every feature an
/// editor gains is a verb here. A host matches it with a `_` arm, which is
/// what lets a new verb arrive without a new version of every editor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Command {
    // typing
    Insert(char),
    Break,
    Backspace,
    Delete,
    // motion
    Left,
    Right,
    Up,
    Down,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    Start,
    End,
    // taking words away and putting them back
    KillToLineEnd,
    KillToLineStart,
    KillSelection,
    KillWordForward,
    KillWordBackward,
    CopySelection,
    Yank,
    /// Put the ring's previous words in place of the ones just yanked
    /// (`M-y`). The ring is the style's, so this crate answers `Ignored`: a
    /// style that keeps a ring of its own is what makes it mean anything.
    YankPop,
    /// Put the ring's words in before the caret (`P`). A host that keeps
    /// whole lines in its own registers decides for itself what "before"
    /// means; this is the plain answer for one that does not.
    PasteBefore,
    Mark,
    Undo,
    /// Put forward an edit an undo took back (`C-r`, `M-_`).
    Redo,
    /// Open a find prompt. The prompt is a style's state, not a buffer edit:
    /// only an editor with a query of its own answers this (`Plain`).
    Find,
    /// Open a find-and-replace prompt, with the two halves kept apart.
    Replace,
    /// Mark the whole draft, from the first character to the last.
    SelectAll,
    /// Swap the character before the caret with the one at it (`C-t`).
    Transpose,
    /// Break the line at the caret and leave it there (`C-o`).
    OpenLine,
    // whole lines (vim's `dd`, `cc`, `yy`)
    KillLine,
    CopyLine,
    ChangeLine,
    // vim's modes
    Normal,
    InsertMode,
    /// Mark whole lines (`V`): the anchor and the caret are at the ends of the
    /// lines they sit on, so a marked line is marked to its break.
    VisualLine,
    Append,
    InsertLineStart,
    AppendLineEnd,
    OpenBelow,
    OpenAbove,
    Visual,
    // the host's own verbs
    Submit,
    Leave,
    Cancel,
    /// Put the caret's drawn row somewhere on the screen (`C-l` in emacs).
    /// Only a host knows the rows, so an editor names the verb and does not
    /// carry it out: the same key can cycle the view from the middle to the
    /// top and bottom on one press after another.
    Recenter,
    /// Hand the draft over to the person's own editor (`C-g` in a plain
    /// field). A terminal and a process belong to the host: the field names
    /// the verb and leaves the words alone, and a host writes them out, runs
    /// `$VISUAL` or `$EDITOR`, and puts back what came home.
    ExternalEditor,
}

/// What an editor did with a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Outcome {
    /// The words or the caret changed.
    Handled,
    /// The key meant nothing here. The host may still want it: this is how a
    /// global key reaches past an editor that is holding the keys.
    Ignored,
    /// The key means something the editor cannot do alone -- hand the form in,
    /// leave the field, put it down. The host owns those.
    Host(Command),
}
