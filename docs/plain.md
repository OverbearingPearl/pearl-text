# The plain field

`plain()` is a key table, not an editor. `Plain` is the editor that goes with
it: a text field that types without a mode, yet still answers the chords a
person expects of a field and can ask a question without becoming a modal
editor. A host keeps one `Plain` beside the draft, reads `query()` to draw a
prompt and hands every key to `handle`. A host with an F1 page draws
`plain_help()`: this table plus the shared arrow and Enter rows.

## Keys with no question open

| Key | Meaning |
|-----|---------|
| `C-z` | undo the last edit |
| `C-y` | redo what undo took back |
| `C-a` | mark the whole draft |
| `C-c` | copy the selection, leaving it marked |
| `C-x` | cut the selection |
| `C-v` | paste the kill string |
| `C-Space` | plant or lift the mark |
| `C-k` | kill to the end of the line |
| `C-g` | hand the draft to the system editor |
| `C-w` | kill the word behind the caret |
| arrows, Home, End, Backspace, Del | the field's own keys |

Printable characters write at the caret. `Enter`, `Esc` and any other key the
host bound as `Submit`, `Leave`, `Cancel`, `Recenter` or `ExternalEditor` come back as
`Outcome::Host` so the host keeps its own meaning for them. `Recenter` is the
one host verb whose key belongs to an editor's table: emacs's `C-l` names it,
but only a host that owns a screen can put the caret's row on it. `ExternalEditor`
is the same kind of verb for the editor a person already has: a terminal and a
process belong to the host, so the field names it (`C-g`, with no question
open) and leaves the words alone; the host writes them out, runs `$VISUAL` or
`$EDITOR`, and puts back what came home. Inside a question `C-g` still cancels.

## Questions

`C-f` opens a find question; `C-r` (or `C-h`, where the terminal delivers it)
opens one with a second half for the replacement. The query is the shared
`Query`: a host draws `prompt()`, `text()` and `replacement()`.

- Letters grow the current half. For a find, each letter moves the caret to
  the match so far; `C-f` inside the question steps to the next one.
- `Tab` trades the two halves, and turns a find into a replacement when it was
  opened without one.
- `Esc` or `C-g` puts the caret back where the question began and writes
  nothing.
- `Enter` confirms. A find leaves the caret on the match; a replacement walks
  the matches with `y` (write one), `n` (leave it), `!` (write the rest) and
  `q` (stop).

A confirmed find is remembered: the next `C-f` starts with its words. A
leading `\v` opts into `pearl-text`'s shared lite pattern dialect; a pattern
the dialect refuses matches nothing rather than falling back to a literal
read.

## Why not one more style

The question state lives with the field, not in `Buffer`, so a host that only
wants a text field can keep using the free `plain_handle` and never own a
query. The vim and emacs editors keep their own state machines; this one does
not borrow theirs, and none of them changes what a key means for another.
