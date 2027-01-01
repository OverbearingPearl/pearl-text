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
`copy_word`) follows GNU Emacs in fundamental mode, and the rules are public
so `pearl-emacs` can ask the same question the caret asks:

- A word character is one whose syntax is `w`: the letters and digits of every
  script, the ideographs and kana, the marks that combine with them, `$` and
  `%`. Underscore is not one, and neither is any punctuation, so `a_b` is two
  words.
- A run of one script is one word: `任务队列` is a single word, and a press of
  `M-f` from its start lands past all four characters. Scripts do not mix, so
  `中文abc` is `中文` then `abc` and `用rust写代码` is `用`, `rust`, `写代码`.
- Emacs's combining categories still join two scripts where it says they do:
  a combining mark stays with its base, and a Han character keeps the hiragana
  or katakana after it, so `你かな` is one word while `你한` is two. Hiragana
  and katakana are one script, and only the step from hiragana into katakana
  splits: `かなカナ` is two words, `カナかな` is one.
- `M-f` stops at the end of the word and leaves the blanks behind it where
  they are: on `one two` from the start it lands at 3, and on `你好，世界。`
  from the start at 2. Punctuation is skipped, never a stop of its own, so the
  next `M-f` crosses `，` and lands at 5. `M-b` is the mirror, and with no word
  left before the end of the buffer either key goes to that end.

`word_end`, `word_start` and `word_span` in `pearl_text` are those three
answers. `word_span` is the word at or after a position, with the non-word
characters before it left out, which is what `M-@`, `M-t` and the case
commands act on.

The table those functions search is `char-syntax`, `char-category-set` and
`char-script-table` read from GNU Emacs 29.4 over every code point: the runs
that are word characters, with their categories and script. It is generated
data, not a hand-kept range list, so a script emacs knows and this crate does
not cannot drift apart.

That split is what lets `pearl-emacs` and `pearl-vim` be libraries a host drives
with its own event loop. A host owns the screen, the event source and the
keyboard encoding; this crate owns the draft and the words an editor speaks.

`Code`, `Key` and `Command` are `#[non_exhaustive]`. A new terminal key or
editor verb arrives as an addition, and a host writes one `_` arm once.
