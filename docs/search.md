# Search

Literal search is the default. `find` and `find_all` take a needle and return
character positions; both styles use them for their ordinary searches, so a
person does not have to escape a dot to find a dot.

## The lite pattern mode

Vim and Emacs disagree about regular expressions. Carrying both dialects would
mean two engines and two sets of bugs in the family's zero-dependency base.
`pearl-text` owns one small dialect instead, and the frontends enter it
explicitly with a leading `\v` (ADR 97). `Needle` is the one shape that reads
the prefix: a style asks it for `find` or `find_all` instead of growing a
second matcher of its own.

The syntax is `. ^ $ * + ? {m,n} [] () |` plus punctuation escapes and the
shorthand classes `\w \W \d \D \s \S` and boundaries `\b \B`. `\(`,
`\)`, `\|` and `\{` are accepted as aliases for hands trained elsewhere.
Groups capture, and `\c` and `\C` switch case folding; replacements expand
`\0`..`\9`, the whole match, and the case controls `\U`, `\L`, `\E`, `\u`
and `\l`. Magic levels, lookaround, POSIX classes and backreferences in the
pattern itself are refused.
An invalid pattern is an explicit `PatternError`, never a silent fall back to a
literal needle.

The engine is bounded: patterns, nodes, repeat counts, matching steps and
results all have limits, nested quantifiers are refused at compile time, and
`find_all` advances on a zero-width match. A host that later needs a full
dialect has a seam to replace the matcher without forking the buffer.
