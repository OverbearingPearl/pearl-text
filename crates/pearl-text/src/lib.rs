//! text --- the words a human is writing, the caret in them, and the
//! vocabulary an editor uses to talk about both.
//!
//! This crate knows nothing about terminals. It has no rendering, no events,
//! no `crossterm` and no clock: [`Buffer`] holds characters and a caret,
//! [`Key`] says what was pressed, [`Command`] says what it means, and
//! [`KeyMap`] is the table that decides the second from the first. That split
//! is what lets `pearl-emacs` and `pearl-vim` be libraries a host drives with
//! its own event loop, and what lets the host rewrite a binding without
//! forking an editor. [`Plain`] adds the state a field needs to answer undo,
//! a clipboard and a find or replace question while still typing without a
//! mode.
//!
//! Positions are counted in characters, never bytes. A title in Chinese is
//! one character per cell, and a caret counted in bytes lands in the middle
//! of one.
//!
//! Search is literal by default: [`find`] and [`find_all`] take a needle and
//! match it exactly. [`Pattern`] is the opt-in alternative -- one small,
//! dependency-free dialect shared by every editor style, never a full regex.

mod buffer;
mod dispatch;
mod input;
mod keymap;
mod pattern;
mod plain;
mod search;
mod words;

pub use buffer::Buffer;
pub use dispatch::{execute, plain_handle};
pub use input::{Code, Command, Key, Outcome};
pub use keymap::{Encoding, KeyMap, Unreachable, help, plain, plain_help};
pub use pattern::{Pattern, PatternError, PatternMatch, ReplacementStyle, expand_replacement};
pub use plain::Plain;
pub use search::{Needle, Query, find, find_all};
pub use words::{word_end, word_span, word_start};
