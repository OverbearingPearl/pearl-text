# pearl-text

The words a human is writing, the caret in them, and the vocabulary an editor
uses to talk about both.

This crate knows nothing about terminals. It has no rendering, no events, no
`crossterm` and no clock: `Buffer` holds characters and a caret, `Key` says
what was pressed, `Command` says what it means, and `KeyMap` is the table that
decides the second from the first. That split is what lets `pearl-emacs` and
`pearl-vim` be libraries a host drives with its own event loop.

It is one of the crates PEARL is written from, and it is meant to be useful
without PEARL: a text buffer and a key table, nothing about a queue.

## Building

```
make lint     # the check suite in ci/
make test     # the stories in crates/*/tests/
```

The suite arrives as a subtree in `ci/` and is shared with the other crates of
this family; `config/ci.toml` is this repository's own.
