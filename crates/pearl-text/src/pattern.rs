//! One lite pattern language for every editor style.
//!
//! This is not a regex engine and it does not try to be one. It is a small,
//! dependency-free dialect whose atoms mean the same thing on both sides of
//! the family: a dot is any character on a line, `+` always repeats, `(` always
//! groups, and `|` always alternates. The traditional spellings `\(`, `\)`,
//! `\|` and `\{` are accepted as aliases so a hand trained elsewhere is not
//! fighting the keyboard, and `\w`, `\d`, `\s`, `\b` (with their negations
//! `\W`, `\D`, `\S`, `\B`) cover the common character classes and word
//! boundaries. There are no magic levels, backreferences, lookaround or
//! POSIX classes. A pattern the dialect does not understand is
//! refused at compile time rather than quietly matching something else.
//!
//! Matches are character ranges, never byte ranges, and keep the contract of
//! [`find`](crate::find) and [`find_all`](crate::find_all): a forward search
//! wraps to the beginning, a backward one stays strictly before `from`, and
//! a pattern that can match empty still advances on every pass of `find_all`.

use std::fmt;

/// Why a pattern could not be compiled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatternError {
    /// A group or a character class was opened and never closed.
    Unclosed,
    /// A closing bracket or parenthesis had no opening partner.
    Unmatched,
    /// A quantifier arrived with nothing to repeat.
    OrphanQuantifier,
    /// A quantifier was placed on something already quantified.
    NestedQuantifier,
    /// An atom only a full regex engine knows was used.
    Unsupported,
    /// A character class named no characters.
    EmptyClass,
    /// The pattern, a repetition count or the compiled form is too large.
    TooComplex,
}

impl fmt::Display for PatternError {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self {
            Self::Unclosed => "an open group or class was not closed",
            Self::Unmatched => "a closing bracket had no opening partner",
            Self::OrphanQuantifier => "a quantifier has nothing to repeat",
            Self::NestedQuantifier => "a quantifier cannot be stacked",
            Self::Unsupported => "that pattern needs a full regex engine",
            Self::EmptyClass => "a character class named no characters",
            Self::TooComplex => "the pattern is too large to compile",
        };
        out.write_str(message)
    }
}

impl std::error::Error for PatternError {}

/// A shorthand character class, the small set every editor's regex shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shorthand {
    Word,
    Digit,
    Space,
}

impl Shorthand {
    fn matches(self, c: char) -> bool {
        match self {
            Self::Word => is_word(c),
            Self::Digit => c.is_ascii_digit(),
            Self::Space => c.is_whitespace(),
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

const MAX_PATTERN: usize = 256;
const MAX_NODES: usize = 512;
const MAX_COUNT: usize = 32;
const STEP_LIMIT: usize = 100_000;
const RESULT_LIMIT: usize = 4_096;

#[derive(Debug, Clone, PartialEq, Eq)]
enum Expr {
    Empty,
    Lit(char),
    Any,
    Start,
    End,
    Class {
        negated: bool,
        ranges: Vec<(char, char)>,
        shorthands: Vec<(Shorthand, bool)>,
    },
    Shorthand {
        kind: Shorthand,
        negated: bool,
    },
    Boundary {
        negated: bool,
    },
    Seq(Vec<Expr>),
    Alt(Vec<Expr>),
    Repeat {
        expr: Box<Expr>,
        min: usize,
        max: Option<usize>,
    },
    Group {
        expr: Box<Expr>,
        index: usize,
    },
}

/// One match of a lite pattern, with its whole range and capture groups.
/// Group zero is always the whole match; groups are `None` when an optional
/// branch did not take part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PatternMatch {
    pub from: usize,
    pub to: usize,
    pub groups: Vec<Option<(usize, usize)>>,
}

impl PatternMatch {
    pub fn range(&self) -> (usize, usize) {
        (self.from, self.to)
    }

    pub fn group(&self, index: usize) -> Option<(usize, usize)> {
        if index == 0 {
            return Some((self.from, self.to));
        }
        self.groups.get(index).copied().flatten()
    }
}

/// Which editor's replacement spelling to expand. Vim writes the whole match
/// as `&`; Emacs writes `\&`. Both accept `\0`..`\9` for the whole match and
/// the capture groups, and both understand the case controls `\U`, `\L`,
/// `\E`, `\u` and `\l`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplacementStyle {
    Vim,
    Emacs,
}

/// A compiled lite pattern.
///
/// Compile once with [`Pattern::compile`], then search as many drafts as the
/// host likes with [`find`](Pattern::find) and [`find_all`](Pattern::find_all).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    expr: Expr,
    empty: bool,
    groups: usize,
    case_insensitive: bool,
}

impl Pattern {
    /// Compile a pattern into the shared dialect. An empty pattern compiles,
    /// but finds nothing: a query the hand has not filled in must not move
    /// the caret on every key.
    pub fn compile(src: &str) -> Result<Self, PatternError> {
        Self::compile_with(src, false)
    }

    /// Compile with case folded, unless the source carries its own `\c` or
    /// `\C` switch, which wins over this default.
    pub fn compile_with(src: &str, case_insensitive: bool) -> Result<Self, PatternError> {
        let (stripped, flag, explicit) = strip_flags(src);
        let source = normalise(&stripped);
        if source.len() > MAX_PATTERN {
            return Err(PatternError::TooComplex);
        }
        let empty = source.is_empty();
        let mut parser = Parser::new(&source)?;
        let expr = parser.parse()?;
        Ok(Self {
            expr,
            empty,
            groups: parser.groups,
            case_insensitive: if explicit { flag } else { case_insensitive },
        })
    }

    /// Where the next match lives, as a character range. A forward search
    /// starts at `from` and wraps; a backward one stays strictly before
    /// `from`, as the literal [`find`](crate::find) does. The first match in
    /// that order wins, and its end is the greediest one the dialect offers.
    pub fn find(&self, chars: &[char], from: usize, backward: bool) -> Option<(usize, usize)> {
        self.find_match(chars, from, backward)
            .map(|found| found.range())
    }

    /// The next match with its capture groups.
    pub fn find_match(&self, chars: &[char], from: usize, backward: bool) -> Option<PatternMatch> {
        if self.empty || chars.is_empty() {
            return None;
        }
        let from = from.min(chars.len());
        let starts: Box<dyn Iterator<Item = usize>> = if backward {
            Box::new((0..from).rev())
        } else {
            Box::new((from..chars.len()).chain(0..from))
        };
        for start in starts {
            if let Some(found) = self.match_at(chars, start) {
                return Some(found);
            }
        }
        None
    }

    /// Every non-overlapping match, left to right, as character ranges. A
    /// zero-width match still advances the start by one, so `a*` cannot hang
    /// on a draft full of letters it does not match.
    pub fn find_all(&self, chars: &[char]) -> Vec<(usize, usize)> {
        self.find_all_matches(chars)
            .into_iter()
            .map(|found| found.range())
            .collect()
    }

    /// Every non-overlapping match with its capture groups.
    pub fn find_all_matches(&self, chars: &[char]) -> Vec<PatternMatch> {
        if self.empty || chars.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut at = 0;
        while at <= chars.len() {
            match self.match_at(chars, at) {
                Some(found_match) => {
                    let end = found_match.to;
                    found.push(found_match);
                    at = if end > at { end } else { at + 1 };
                }
                None => at += 1,
            }
        }
        found
    }

    fn match_at(&self, chars: &[char], at: usize) -> Option<PatternMatch> {
        let mut steps = STEP_LIMIT;
        if self.groups == 0 {
            let end = ends_plain(&self.expr, chars, at, &mut steps, self.case_insensitive)
                .into_iter()
                .next()?;
            return Some(PatternMatch {
                from: at,
                to: end,
                groups: Vec::new(),
            });
        }
        let state = State {
            pos: at,
            caps: vec![None; self.groups + 1],
        };
        let mut end = matches(&self.expr, chars, state, &mut steps, self.case_insensitive)
            .into_iter()
            .next()?;
        if end.caps.is_empty() {
            end.caps = vec![None; self.groups + 1];
        }
        end.caps[0] = Some((at, end.pos));
        Some(PatternMatch {
            from: at,
            to: end.pos,
            groups: end.caps,
        })
    }
}

/// Pull a leading `\c` or `\C` switch out of a pattern, outside classes and
/// escaped backslashes. The last switch wins; `\c` folds case and `\C` makes
/// it sensitive again.
fn strip_flags(src: &str) -> (String, bool, bool) {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut insensitive = false;
    let mut explicit = false;
    let mut in_class = false;
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c == '[' && !in_class {
            in_class = true;
            out.push(c);
            at += 1;
            continue;
        }
        if c == ']' && in_class {
            in_class = false;
            out.push(c);
            at += 1;
            continue;
        }
        if c == '\\' && at + 1 < chars.len() {
            let next = chars[at + 1];
            if !in_class && matches!(next, 'c' | 'C') {
                insensitive = next == 'c';
                explicit = true;
                at += 2;
                continue;
            }
            out.push(c);
            out.push(next);
            at += 2;
            continue;
        }
        out.push(c);
        at += 1;
    }
    (out, insensitive, explicit)
}

fn fold(c: char) -> char {
    c.to_lowercase().next().unwrap_or(c)
}

fn chars_equal(left: char, right: char, case_insensitive: bool) -> bool {
    left == right || (case_insensitive && fold(left) == fold(right))
}

/// Write one piece of replacement text under the current case controls.
fn append_cased(out: &mut String, text: &str, mode: &mut CaseMode, next: &mut Option<bool>) {
    for ch in text.chars() {
        let upper = match next.take() {
            Some(flag) => Some(flag),
            None => match mode {
                CaseMode::None => None,
                CaseMode::Upper => Some(true),
                CaseMode::Lower => Some(false),
            },
        };
        match upper {
            Some(true) => out.extend(ch.to_uppercase()),
            Some(false) => out.extend(ch.to_lowercase()),
            None => out.push(ch),
        }
    }
}

#[derive(Clone, Copy)]
enum CaseMode {
    None,
    Upper,
    Lower,
}

/// Expand a replacement template against a match. Group zero is the whole
/// match; `\1`..`\9` name the capture groups, and missing groups expand to
/// nothing. The spelling follows the editor's replacement syntax.
pub fn expand_replacement(
    template: &str,
    chars: &[char],
    matched: &PatternMatch,
    style: ReplacementStyle,
) -> String {
    let template: Vec<char> = template.chars().collect();
    let mut out = String::new();
    let mut mode = CaseMode::None;
    let mut next: Option<bool> = None;
    let mut at = 0;
    let push_group =
        |out: &mut String, index: usize, mode: &mut CaseMode, next: &mut Option<bool>| {
            let Some((from, to)) = matched.group(index) else {
                return;
            };
            if from >= to || to > chars.len() {
                return;
            }
            let words: String = chars[from..to].iter().collect();
            append_cased(out, &words, mode, next);
        };
    while at < template.len() {
        let c = template[at];
        if style == ReplacementStyle::Vim && c == '&' {
            push_group(&mut out, 0, &mut mode, &mut next);
            at += 1;
            continue;
        }
        if c == '\\' && at + 1 < template.len() {
            let next_char = template[at + 1];
            match next_char {
                '0' | '&' => push_group(&mut out, 0, &mut mode, &mut next),
                '1'..='9' => push_group(
                    &mut out,
                    (next_char as u8 - b'0') as usize,
                    &mut mode,
                    &mut next,
                ),
                '\\' => append_cased(&mut out, "\\", &mut mode, &mut next),
                'U' => mode = CaseMode::Upper,
                'L' => mode = CaseMode::Lower,
                'E' => mode = CaseMode::None,
                'u' => next = Some(true),
                'l' => next = Some(false),
                'n' | 'r' => append_cased(&mut out, "\n", &mut mode, &mut next),
                't' => append_cased(&mut out, "\t", &mut mode, &mut next),
                other => append_cased(&mut out, &other.to_string(), &mut mode, &mut next),
            }
            at += 2;
            continue;
        }
        append_cased(&mut out, &c.to_string(), &mut mode, &mut next);
        at += 1;
    }
    out
}

/// Turn traditional group and alternation spellings into the one dialect.
/// Other backslash forms are left alone for the parser to accept or refuse.
fn normalise(src: &str) -> String {
    let chars: Vec<char> = src.chars().collect();
    let mut out = String::with_capacity(src.len());
    let mut at = 0;
    while at < chars.len() {
        if chars[at] == '\\' && at + 1 < chars.len() {
            let next = chars[at + 1];
            if matches!(next, '(' | ')' | '|' | '{') {
                out.push(next);
                at += 2;
                continue;
            }
        }
        out.push(chars[at]);
        at += 1;
    }
    out
}

struct Parser {
    chars: Vec<char>,
    at: usize,
    nodes: usize,
    groups: usize,
}

impl Parser {
    fn new(source: &str) -> Result<Self, PatternError> {
        Ok(Self {
            chars: source.chars().collect(),
            at: 0,
            nodes: 0,
            groups: 0,
        })
    }

    fn parse(&mut self) -> Result<Expr, PatternError> {
        let expr = self.alt()?;
        if self.at != self.chars.len() {
            return Err(PatternError::Unmatched);
        }
        Ok(expr)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.at).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.at += 1;
        Some(c)
    }

    fn node<T>(&mut self, value: T) -> Result<T, PatternError> {
        self.nodes += 1;
        if self.nodes > MAX_NODES {
            Err(PatternError::TooComplex)
        } else {
            Ok(value)
        }
    }

    fn alt(&mut self) -> Result<Expr, PatternError> {
        let mut branches = vec![self.seq()?];
        while self.peek() == Some('|') {
            self.bump();
            branches.push(self.seq()?);
        }
        if branches.len() == 1 {
            Ok(branches.pop().expect("one branch"))
        } else {
            self.node(Expr::Alt(branches))
        }
    }

    fn seq(&mut self) -> Result<Expr, PatternError> {
        let mut parts = Vec::new();
        while let Some(c) = self.peek() {
            if c == '|' || c == ')' {
                break;
            }
            parts.push(self.repeat()?);
        }
        match parts.len() {
            0 => Ok(Expr::Empty),
            1 => Ok(parts.pop().expect("one part")),
            _ => self.node(Expr::Seq(parts)),
        }
    }

    fn repeat(&mut self) -> Result<Expr, PatternError> {
        let atom = self.atom()?;
        let (min, max) = match self.peek() {
            Some('*') => {
                self.bump();
                (0, None)
            }
            Some('+') => {
                self.bump();
                (1, None)
            }
            Some('?') => {
                self.bump();
                (0, Some(1))
            }
            Some('{') => {
                self.bump();
                self.bounded()?
            }
            _ => return Ok(atom),
        };
        if quantified(&atom) || matches!(self.peek(), Some('*' | '+' | '?' | '{')) {
            return Err(PatternError::NestedQuantifier);
        }
        self.node(Expr::Repeat {
            expr: Box::new(atom),
            min,
            max,
        })
    }

    fn bounded(&mut self) -> Result<(usize, Option<usize>), PatternError> {
        let min = self.number()?;
        match self.bump() {
            Some('}') => Ok((min, Some(min))),
            Some(',') if self.peek() == Some('}') => {
                self.bump();
                Ok((min, None))
            }
            Some(',') => {
                let max = self.number()?;
                if self.bump() != Some('}') {
                    return Err(PatternError::Unsupported);
                }
                if max < min || max > MAX_COUNT {
                    return Err(PatternError::TooComplex);
                }
                Ok((min, Some(max)))
            }
            _ => Err(PatternError::Unsupported),
        }
    }

    fn number(&mut self) -> Result<usize, PatternError> {
        let start = self.at;
        while self.peek().is_some_and(|c| c.is_ascii_digit()) {
            self.bump();
        }
        if self.at == start {
            return Err(PatternError::Unsupported);
        }
        let digits: String = self.chars[start..self.at].iter().collect();
        match digits.parse::<usize>() {
            Ok(n) if n <= MAX_COUNT => Ok(n),
            _ => Err(PatternError::TooComplex),
        }
    }

    fn atom(&mut self) -> Result<Expr, PatternError> {
        let Some(c) = self.bump() else {
            return Err(PatternError::OrphanQuantifier);
        };
        match c {
            '(' => {
                self.groups += 1;
                let index = self.groups;
                let inner = self.alt()?;
                if self.bump() != Some(')') {
                    return Err(PatternError::Unclosed);
                }
                self.node(Expr::Group {
                    expr: Box::new(inner),
                    index,
                })
            }
            '[' => self.class(),
            '.' => self.node(Expr::Any),
            '^' => self.node(Expr::Start),
            '$' => self.node(Expr::End),
            '\\' => self.escape(),
            '*' | '+' | '?' | '{' | '}' | ')' => Err(PatternError::OrphanQuantifier),
            c => self.node(Expr::Lit(c)),
        }
    }

    fn escape(&mut self) -> Result<Expr, PatternError> {
        let Some(c) = self.bump() else {
            return Err(PatternError::Unsupported);
        };
        let atom = match c {
            'w' => Some((Shorthand::Word, false)),
            'W' => Some((Shorthand::Word, true)),
            'd' => Some((Shorthand::Digit, false)),
            'D' => Some((Shorthand::Digit, true)),
            's' => Some((Shorthand::Space, false)),
            'S' => Some((Shorthand::Space, true)),
            _ => None,
        };
        if let Some((kind, negated)) = atom {
            return self.node(Expr::Shorthand { kind, negated });
        }
        if c == 'b' {
            return self.node(Expr::Boundary { negated: false });
        }
        if c == 'B' {
            return self.node(Expr::Boundary { negated: true });
        }
        let literal = match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '.' | '*' | '+' | '?' | '[' | ']' | '{' | '}' | '^' | '$' | '\\' | '-' | '/' => c,
            _ => return Err(PatternError::Unsupported),
        };
        self.node(Expr::Lit(literal))
    }

    fn class(&mut self) -> Result<Expr, PatternError> {
        let negated = self.peek() == Some('^');
        if negated {
            self.bump();
        }
        let mut ranges = Vec::new();
        let mut shorthands = Vec::new();
        let mut first = true;
        while let Some(c) = self.peek() {
            if c == ']' && !first {
                self.bump();
                if ranges.is_empty() && shorthands.is_empty() {
                    return Err(PatternError::EmptyClass);
                }
                return self.node(Expr::Class {
                    negated,
                    ranges,
                    shorthands,
                });
            }
            first = false;
            let low = match self.class_atom()? {
                ClassAtom::Shorthand(kind, negated) => {
                    shorthands.push((kind, negated));
                    continue;
                }
                ClassAtom::Char(c) => c,
            };
            if self.peek() == Some('-') {
                self.bump();
                if matches!(self.peek(), Some(']') | None) {
                    ranges.push((low, '-'));
                } else {
                    let ClassAtom::Char(high) = self.class_atom()? else {
                        return Err(PatternError::Unsupported);
                    };
                    if high < low {
                        return Err(PatternError::Unsupported);
                    }
                    ranges.push((low, high));
                }
            } else {
                ranges.push((low, low));
            }
        }
        Err(PatternError::Unclosed)
    }

    fn class_atom(&mut self) -> Result<ClassAtom, PatternError> {
        let c = self.bump().ok_or(PatternError::Unclosed)?;
        if c == '\\' {
            let escaped = self.bump().ok_or(PatternError::Unsupported)?;
            return match escaped {
                'n' => Ok(ClassAtom::Char('\n')),
                't' => Ok(ClassAtom::Char('\t')),
                'r' => Ok(ClassAtom::Char('\r')),
                ']' | '-' | '^' | '[' | '\\' => Ok(ClassAtom::Char(escaped)),
                'w' => Ok(ClassAtom::Shorthand(Shorthand::Word, false)),
                'W' => Ok(ClassAtom::Shorthand(Shorthand::Word, true)),
                'd' => Ok(ClassAtom::Shorthand(Shorthand::Digit, false)),
                'D' => Ok(ClassAtom::Shorthand(Shorthand::Digit, true)),
                's' => Ok(ClassAtom::Shorthand(Shorthand::Space, false)),
                'S' => Ok(ClassAtom::Shorthand(Shorthand::Space, true)),
                _ => Err(PatternError::Unsupported),
            };
        }
        if c == '[' && self.peek() == Some(':') {
            return Err(PatternError::Unsupported);
        }
        Ok(ClassAtom::Char(c))
    }
}

enum ClassAtom {
    Char(char),
    Shorthand(Shorthand, bool),
}

fn quantified(expr: &Expr) -> bool {
    match expr {
        Expr::Repeat { .. } => true,
        Expr::Group { expr, .. } => quantified(expr),
        Expr::Seq(parts) | Expr::Alt(parts) => parts.iter().any(quantified),
        _ => false,
    }
}

/// One position reached by a match, with the capture ranges gathered so far.
#[derive(Clone)]
struct State {
    pos: usize,
    caps: Vec<Option<(usize, usize)>>,
}

fn class_inside(
    c: char,
    range: &[(char, char)],
    shorthands: &[(Shorthand, bool)],
    case_insensitive: bool,
) -> bool {
    let in_range = range.iter().any(|(low, high)| {
        (*low <= c && c <= *high)
            || (case_insensitive && {
                let folded = fold(c);
                fold(*low) <= folded && folded <= fold(*high)
            })
    });
    in_range
        || shorthands
            .iter()
            .any(|(kind, negated)| kind.matches(c) != *negated)
}

/// Every state this expression can reach from the one given, in the order a
/// greedy hand would try them. The shared step budget keeps a small dialect
/// from growing into a pathological backtracker.
fn matches(
    expr: &Expr,
    chars: &[char],
    state: State,
    steps: &mut usize,
    case_insensitive: bool,
) -> Vec<State> {
    if *steps == 0 {
        return Vec::new();
    }
    *steps -= 1;
    let State { pos, caps } = state;
    let keep = |pos: usize, caps: &Vec<Option<(usize, usize)>>| State {
        pos,
        caps: caps.clone(),
    };
    let out = match expr {
        Expr::Empty => vec![keep(pos, &caps)],
        Expr::Lit(c) => match chars.get(pos) {
            Some(found) if chars_equal(*found, *c, case_insensitive) => {
                vec![keep(pos + 1, &caps)]
            }
            _ => Vec::new(),
        },
        Expr::Any => {
            if pos < chars.len() && chars[pos] != '\n' {
                vec![keep(pos + 1, &caps)]
            } else {
                Vec::new()
            }
        }
        Expr::Start => {
            if pos == 0 || chars.get(pos.wrapping_sub(1)) == Some(&'\n') {
                vec![keep(pos, &caps)]
            } else {
                Vec::new()
            }
        }
        Expr::End => {
            if pos == chars.len() || chars.get(pos) == Some(&'\n') {
                vec![keep(pos, &caps)]
            } else {
                Vec::new()
            }
        }
        Expr::Class {
            negated,
            ranges,
            shorthands,
        } => match chars.get(pos) {
            Some(c) if class_inside(*c, ranges, shorthands, case_insensitive) != *negated => {
                vec![keep(pos + 1, &caps)]
            }
            _ => Vec::new(),
        },
        Expr::Shorthand { kind, negated } => match chars.get(pos) {
            Some(c) if kind.matches(*c) != *negated => vec![keep(pos + 1, &caps)],
            _ => Vec::new(),
        },
        Expr::Boundary { negated } => {
            let before = pos > 0 && is_word(chars[pos - 1]);
            let after = pos < chars.len() && is_word(chars[pos]);
            if (before != after) != *negated {
                vec![keep(pos, &caps)]
            } else {
                Vec::new()
            }
        }
        Expr::Alt(branches) => {
            let mut all = Vec::new();
            for branch in branches {
                all.extend(matches(
                    branch,
                    chars,
                    keep(pos, &caps),
                    steps,
                    case_insensitive,
                ));
                if all.len() > RESULT_LIMIT {
                    break;
                }
            }
            all
        }
        Expr::Seq(parts) => {
            let mut current = vec![keep(pos, &caps)];
            for part in parts {
                let mut next = Vec::new();
                for state in current {
                    next.extend(matches(part, chars, state, steps, case_insensitive));
                    if next.len() > RESULT_LIMIT {
                        break;
                    }
                }
                current = next;
                if current.is_empty() {
                    break;
                }
            }
            current
        }
        Expr::Repeat { expr, min, max } => {
            let cap = max.unwrap_or_else(|| chars.len().saturating_sub(pos) + 1);
            if cap < *min {
                return Vec::new();
            }
            let mut levels: Vec<Vec<State>> = vec![vec![keep(pos, &caps)]];
            let mut count = 0usize;
            while count < cap {
                let previous = levels.last().expect("a level exists");
                let mut next = Vec::new();
                for state in previous.clone() {
                    next.extend(matches(expr, chars, state, steps, case_insensitive));
                    if next.len() > RESULT_LIMIT {
                        break;
                    }
                }
                let mut seen = Vec::new();
                next.retain(|state| {
                    if seen.contains(&state.pos) {
                        false
                    } else {
                        seen.push(state.pos);
                        true
                    }
                });
                if next.is_empty()
                    || (next.len() == previous.len()
                        && next
                            .iter()
                            .zip(previous)
                            .all(|(left, right)| left.pos == right.pos))
                {
                    break;
                }
                levels.push(next);
                count += 1;
            }
            let mut all = Vec::new();
            if *min < levels.len() {
                for count in (*min..levels.len()).rev() {
                    all.extend(levels[count].iter().cloned());
                    if all.len() > RESULT_LIMIT {
                        break;
                    }
                }
            }
            all
        }
        Expr::Group { expr, index } => {
            let start = pos;
            let mut found = matches(expr, chars, keep(pos, &caps), steps, case_insensitive);
            for state in &mut found {
                if *index < state.caps.len() {
                    state.caps[*index] = Some((start, state.pos));
                }
            }
            found
        }
    };
    out.into_iter().take(RESULT_LIMIT).collect()
}

/// The fast path for patterns with no capture groups: plain end positions,
/// without a capture vector on every state.
fn ends_plain(
    expr: &Expr,
    chars: &[char],
    pos: usize,
    steps: &mut usize,
    case_insensitive: bool,
) -> Vec<usize> {
    if *steps == 0 {
        return Vec::new();
    }
    *steps -= 1;
    let out = match expr {
        Expr::Empty => vec![pos],
        Expr::Lit(c) => match chars.get(pos) {
            Some(found) if chars_equal(*found, *c, case_insensitive) => vec![pos + 1],
            _ => Vec::new(),
        },
        Expr::Any => {
            if pos < chars.len() && chars[pos] != '\n' {
                vec![pos + 1]
            } else {
                Vec::new()
            }
        }
        Expr::Start => {
            if pos == 0 || chars.get(pos.wrapping_sub(1)) == Some(&'\n') {
                vec![pos]
            } else {
                Vec::new()
            }
        }
        Expr::End => {
            if pos == chars.len() || chars.get(pos) == Some(&'\n') {
                vec![pos]
            } else {
                Vec::new()
            }
        }
        Expr::Class {
            negated,
            ranges,
            shorthands,
        } => match chars.get(pos) {
            Some(c) if class_inside(*c, ranges, shorthands, case_insensitive) != *negated => {
                vec![pos + 1]
            }
            _ => Vec::new(),
        },
        Expr::Shorthand { kind, negated } => match chars.get(pos) {
            Some(c) if kind.matches(*c) != *negated => vec![pos + 1],
            _ => Vec::new(),
        },
        Expr::Boundary { negated } => {
            let before = pos > 0 && is_word(chars[pos - 1]);
            let after = pos < chars.len() && is_word(chars[pos]);
            if (before != after) != *negated {
                vec![pos]
            } else {
                Vec::new()
            }
        }
        Expr::Alt(branches) => {
            let mut all = Vec::new();
            for branch in branches {
                all.extend(ends_plain(branch, chars, pos, steps, case_insensitive));
                if all.len() > RESULT_LIMIT {
                    break;
                }
            }
            all
        }
        Expr::Seq(parts) => {
            let mut current = vec![pos];
            for part in parts {
                let mut next = Vec::new();
                for at in current {
                    next.extend(ends_plain(part, chars, at, steps, case_insensitive));
                    if next.len() > RESULT_LIMIT {
                        break;
                    }
                }
                current = next;
                if current.is_empty() {
                    break;
                }
            }
            current
        }
        Expr::Repeat { expr, min, max } => {
            let cap = max.unwrap_or_else(|| chars.len().saturating_sub(pos) + 1);
            if cap < *min {
                return Vec::new();
            }
            let mut levels: Vec<Vec<usize>> = vec![vec![pos]];
            let mut count = 0usize;
            while count < cap {
                let previous = levels.last().expect("a level exists");
                let mut next = Vec::new();
                for at in previous {
                    next.extend(ends_plain(expr, chars, *at, steps, case_insensitive));
                    if next.len() > RESULT_LIMIT {
                        break;
                    }
                }
                let mut seen = Vec::new();
                next.retain(|at| {
                    if seen.contains(at) {
                        false
                    } else {
                        seen.push(*at);
                        true
                    }
                });
                if next.is_empty() || next == *previous {
                    break;
                }
                levels.push(next);
                count += 1;
            }
            let mut all = Vec::new();
            if *min < levels.len() {
                for count in (*min..levels.len()).rev() {
                    all.extend(levels[count].iter().copied());
                    if all.len() > RESULT_LIMIT {
                        break;
                    }
                }
            }
            all
        }
        Expr::Group { expr, .. } => ends_plain(expr, chars, pos, steps, case_insensitive),
    };
    out.into_iter().take(RESULT_LIMIT).collect()
}
