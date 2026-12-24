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

## Versions

`0.1.0` is the first release, and the shape is meant to hold. A `0.1.x`
release adds; it does not change what is already here.

`Command` is the vocabulary, and it grows every time an editor learns a
verb; `Code` grows when a terminal invents a key; `Key` grows when a
terminal reports a modifier this crate has not met. All three are
`#[non_exhaustive]`, so a host writes one `_` arm once and a new one
arrives without a new release of the host.

A change that cannot be an addition is `0.2.0`, and its notes say the one line
a host edits.

## Searching with a pattern

`find` and `find_all` match a needle literally. A style that needs patterns
compiles one with `Pattern::compile` and gets a single, dependency-free
dialect shared by every editor: `.`, `^`, `$`, `*`, `+`, `?`, `{m,n}`, `[abc]`,
`(...)`, `|` and escaped punctuation. The traditional `\(`, `\)`, `\|` and
`\{` spellings are accepted as aliases. There are no magic levels,
backreferences, lookaround or POSIX classes; a pattern outside the dialect is
refused with `PatternError` rather than matching something unexpected.
`Pattern::find` and `Pattern::find_all` keep the same character ranges, wrap
rules and empty-pattern behaviour as the literal functions.

## Building

```
make lint     # the check suite in ci/
make test     # the stories in crates/*/tests/
```

The suite arrives as a subtree in `ci/` and is shared with the other crates of
this family; `config/ci.toml` is this repository's own.

## In the family

- **Built on:** nothing -- this is the ground the others stand on.
- **Used by:** [pearl-vim](https://crates.io/crates/pearl-vim),
  [pearl-emacs](https://crates.io/crates/pearl-emacs),
  [pearl-input](https://crates.io/crates/pearl-input),
  [pearl-ui](https://crates.io/crates/pearl-ui) in
  [pearl-agent](https://crates.io/crates/pearl-agent), and
  [pearl-keys-playground](https://crates.io/crates/pearl-keys-playground).

See [the family map](https://github.com/OverbearingPearl/pearl-agent#the-family) for the whole set.
