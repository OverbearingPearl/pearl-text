# Buffer and vocabulary

`pearl-text` knows nothing about terminals. It has no rendering, no events, no
`crossterm` and no clock.

- `Buffer` holds characters and a caret. Positions count characters, not bytes,
  so a host never has to guess which half of a Chinese character an index names.
- `Key` says what was pressed; `Code` names a terminal key.
- `Command` says what it means.
- `Buffer::begin_group` and `Buffer::end_group` fold the edits between them
  into one undo step, and `Buffer::revision` moves whenever the words change,
  so an editor can tell an edit happened without cloning the draft.
- `KeyMap` is the table that decides the second from the first.

## Where a word ends

Moving and killing by word (`word_left`, `word_right`, `kill_word`,
`copy_word`) groups letters, digits and `_` into one word and gives
punctuation a word of its own. Chinese and Japanese have no spaces to read a
boundary from, and this crate carries no dictionary, so a character of those
scripts is a word of one: `M-b` and `M-f` step one character at a time
through `任务队列` rather than swallowing the run, and a Latin run inside a
Han sentence (`用rust写代码`) still moves as one word. Korean is not treated
this way because it writes spaces between its words.

That split is what lets `pearl-emacs` and `pearl-vim` be libraries a host drives
with its own event loop. A host owns the screen, the event source and the
keyboard encoding; this crate owns the draft and the words an editor speaks.

`Code`, `Key` and `Command` are `#[non_exhaustive]`. A new terminal key or
editor verb arrives as an addition, and a host writes one `_` arm once.
