# pearl-text

The words a human is writing, the caret in them, and the vocabulary an editor
uses to talk about both.

No terminal, no events, no clock: `Buffer` holds characters and a caret, `Key`
says what was pressed, `Command` says what it means, and `KeyMap` decides the
second from the first. Hosts such as `pearl-vim` and `pearl-emacs` own the
screen; this crate owns the draft and the edit vocabulary. It is useful without
PEARL and knows nothing about a queue.

```sh
make lint     # the check suite in ci/
make test     # the stories in crates/*/tests/
```

`ci/` is a subtree of `ci-rust`, shared with the rest of the family.
`config/ci.toml` is this repository's own policy.

## Details

| Document | What it holds |
|----------|---------------|
| [docs/buffer.md](docs/buffer.md) | Buffer, caret, `Key`, `Command`, `KeyMap`, non-exhaustive enums |
| [docs/plain.md](docs/plain.md) | The `Plain` field: clipboard, undo, find and replace without a mode |
| [docs/search.md](docs/search.md) | Literal search, the shared `Needle`, and the bounded lite pattern dialect |
| [docs/versions.md](docs/versions.md) | What a `0.1.x` release promises |

## In the family

- **Built on:** nothing — this is the ground the others stand on.
- **Used by:** [pearl-vim](https://github.com/OverbearingPearl/pearl-vim),
  [pearl-emacs](https://github.com/OverbearingPearl/pearl-emacs),
  [pearl-input](https://github.com/OverbearingPearl/pearl-tui),
  [pearl-ui](https://github.com/OverbearingPearl/pearl-agent),
  [pearl-keys-playground](https://github.com/OverbearingPearl/pearl-keys-playground),
  and the editors inside [pearl-agent](https://github.com/OverbearingPearl/pearl-agent).

See [the family map](https://github.com/OverbearingPearl/pearl-agent#the-family)
for the whole set.
