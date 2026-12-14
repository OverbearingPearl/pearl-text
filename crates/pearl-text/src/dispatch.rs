//! Turning a key or a command into an edit. This is the vocabulary shared by
//! every editor style: a host translates what it hears into a [`Command`] and
//! runs it against a [`Buffer`], keeping the killed words for as long as it
//! keeps the field.

use crate::{Buffer, Code, Command, Key, KeyMap, Outcome};

/// Answer a key for a plain text field: the table's commands, and a printable
/// character when the table has nothing to say.
///
/// `killed` is the host's, not this call's. A plain table may bind a kill and
/// a yank, and those are two keypresses: a ring made fresh for each one would
/// hold nothing by the time the second arrives, and the yank would silently do
/// nothing. The host keeps the string for as long as it keeps the field.
pub fn plain_handle(key: Key, buffer: &mut Buffer, map: &KeyMap, killed: &mut String) -> Outcome {
    if let Some(command) = map.on(key) {
        return match command {
            Command::Submit | Command::Leave | Command::Cancel => Outcome::Host(command),
            other => execute(other, buffer, killed).unwrap_or(Outcome::Ignored),
        };
    }
    match key.code {
        Code::Char(c) if !key.ctrl && !key.alt => {
            buffer.insert(&c.to_string());
            Outcome::Handled
        }
        _ => Outcome::Ignored,
    }
}

/// Run one command against a buffer, for the commands that are the same in
/// every editor. `None` means the command belongs to an editor's own modes.
pub fn execute(command: Command, buffer: &mut Buffer, killed: &mut String) -> Option<Outcome> {
    let outcome = match command {
        Command::Insert(c) => {
            buffer.insert(&c.to_string());
            Outcome::Handled
        }
        Command::Break => {
            buffer.break_line();
            Outcome::Handled
        }
        Command::Backspace => {
            buffer.backspace();
            Outcome::Handled
        }
        Command::Delete => {
            buffer.delete();
            Outcome::Handled
        }
        Command::Left => {
            buffer.left();
            Outcome::Handled
        }
        Command::Right => {
            buffer.right();
            Outcome::Handled
        }
        Command::Up => {
            buffer.up();
            Outcome::Handled
        }
        Command::Down => {
            buffer.down();
            Outcome::Handled
        }
        Command::WordLeft => {
            buffer.word_left();
            Outcome::Handled
        }
        Command::WordRight => {
            buffer.word_right();
            Outcome::Handled
        }
        Command::LineStart => {
            buffer.line_start();
            Outcome::Handled
        }
        Command::LineEnd => {
            buffer.line_end();
            Outcome::Handled
        }
        Command::Start => {
            buffer.first();
            Outcome::Handled
        }
        Command::End => {
            buffer.last();
            Outcome::Handled
        }
        Command::KillToLineEnd => {
            *killed = buffer.kill_to_end();
            Outcome::Handled
        }
        Command::KillToLineStart => {
            *killed = buffer.kill_to_start();
            Outcome::Handled
        }
        Command::KillWordForward => {
            *killed = buffer.kill_word(true);
            Outcome::Handled
        }
        Command::KillWordBackward => {
            *killed = buffer.kill_word(false);
            Outcome::Handled
        }
        Command::Transpose => {
            buffer.transpose();
            Outcome::Handled
        }
        Command::OpenLine => {
            buffer.open_line();
            Outcome::Handled
        }
        Command::KillSelection => match buffer.selection() {
            Some((from, to)) => {
                *killed = buffer.cut(from, to);
                Outcome::Handled
            }
            None => Outcome::Ignored,
        },
        Command::CopySelection => match buffer.selection() {
            Some((from, to)) => {
                let words = buffer.text().chars().skip(from).take(to - from);
                *killed = words.collect();
                buffer.clear_mark();
                Outcome::Handled
            }
            None => Outcome::Ignored,
        },
        // The ring's history belongs to a style: this crate has one string
        // and no notion of what came before it.
        Command::YankPop => Outcome::Ignored,
        Command::Yank => {
            if killed.is_empty() {
                Outcome::Ignored
            } else {
                buffer.insert(killed);
                Outcome::Handled
            }
        }
        Command::PasteBefore => {
            if killed.is_empty() {
                Outcome::Ignored
            } else {
                buffer.insert(killed);
                Outcome::Handled
            }
        }
        Command::Mark => {
            buffer.toggle_mark();
            Outcome::Handled
        }
        Command::Undo => {
            buffer.undo();
            Outcome::Handled
        }
        Command::Redo => {
            buffer.redo();
            Outcome::Handled
        }
        Command::SelectAll => {
            buffer.set_caret(buffer.len_chars());
            buffer.set_mark(0);
            Outcome::Handled
        }
        // A find or a replace is a style's state, not a buffer verb. An
        // editor with a query answers it before it gets here.
        _ => return None,
    };
    Some(outcome)
}
