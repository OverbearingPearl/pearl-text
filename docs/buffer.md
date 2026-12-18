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

That split is what lets `pearl-emacs` and `pearl-vim` be libraries a host drives
with its own event loop. A host owns the screen, the event source and the
keyboard encoding; this crate owns the draft and the words an editor speaks.

`Code`, `Key` and `Command` are `#[non_exhaustive]`. A new terminal key or
editor verb arrives as an addition, and a host writes one `_` arm once.
