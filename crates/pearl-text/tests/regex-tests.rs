//! Stories of the lite pattern language: one dialect for every editor style,
//! with no dependency, no magic modes and no general regex engine behind it.

use pearl_text::{Pattern, PatternError};
use rstest::rstest;

#[rstest]
fn given_a_dot_when_a_pattern_finds_then_any_character_on_the_line_matches() {
    let pattern = Pattern::compile("a.c").expect("a dot is part of the dialect");

    assert_eq!(
        pattern.find(&['x', 'a', 'b', 'c', 'a', ' ', 'c'], 0, false),
        Some((1, 4))
    );
}

#[rstest]
fn given_a_dot_when_it_reaches_a_line_break_then_it_stops_there() {
    let pattern = Pattern::compile("a.b").expect("a dot is part of the dialect");

    assert_eq!(
        pattern.find(&['a', '\n', 'b', 'a', '\n', 'b'], 0, false),
        None
    );
}

#[rstest]
fn given_line_anchors_when_a_pattern_finds_then_only_line_edges_match() {
    let start = Pattern::compile("^fn").expect("an anchor is part of the dialect");
    let end = Pattern::compile("end$").expect("an anchor is part of the dialect");
    let chars: Vec<char> = "one fncall\nfn start\nand end".chars().collect();

    assert_eq!(start.find(&chars, 0, false), Some((11, 13)));
    assert_eq!(end.find(&chars, 0, false), Some((24, 27)));
}

#[rstest]
fn given_a_greedy_quantifier_when_a_pattern_finds_then_it_takes_the_longest_run() {
    let pattern = Pattern::compile("a+").expect("a quantifier is part of the dialect");

    assert_eq!(
        pattern.find(&['b', 'a', 'a', 'a', 'c'], 0, false),
        Some((1, 4))
    );
}

#[rstest]
fn given_an_optional_atom_when_a_pattern_finds_then_zero_or_one_character_matches() {
    let pattern = Pattern::compile("colou?r").expect("a quantifier is part of the dialect");

    assert_eq!(
        pattern.find(
            &"the color and the colour".chars().collect::<Vec<_>>(),
            0,
            false
        ),
        Some((4, 9))
    );
}

#[rstest]
fn given_a_character_class_when_a_pattern_finds_then_ranges_and_negation_work() {
    let range = Pattern::compile("[a-c]+").expect("a class is part of the dialect");
    let negated = Pattern::compile("[^0-9]").expect("a class is part of the dialect");

    assert_eq!(
        range.find(&"zzabc!".chars().collect::<Vec<_>>(), 0, false),
        Some((2, 5))
    );
    assert_eq!(negated.find(&['1', '2', 'x'], 0, false), Some((2, 3)));
}

#[rstest]
fn given_alternatives_when_a_pattern_finds_then_either_branch_matches() {
    let pattern = Pattern::compile("cat|dog").expect("alternation is part of the dialect");
    let chars: Vec<char> = "a dog then a cat".chars().collect();

    assert_eq!(pattern.find(&chars, 0, false), Some((2, 5)));
}

#[rstest]
fn given_a_group_when_a_quantifier_follows_it_then_the_whole_group_repeats() {
    let pattern = Pattern::compile("(ab)+").expect("groups are part of the dialect");

    assert_eq!(
        pattern.find(&"xabababy".chars().collect::<Vec<_>>(), 0, false),
        Some((1, 7))
    );
}

#[rstest]
fn given_traditional_spellings_when_a_pattern_is_compiled_then_groups_and_alternation_work() {
    let pattern = Pattern::compile(r"\(foo\|bar\)").expect("traditional spellings are aliases");
    let chars: Vec<char> = "a bar and a foo".chars().collect();

    assert_eq!(pattern.find(&chars, 0, false), Some((2, 5)));
}

#[rstest]
fn given_a_bounded_repetition_when_a_pattern_finds_then_the_counts_are_honoured() {
    let pattern = Pattern::compile("a{2,3}").expect("bounded repetition is part of the dialect");

    assert_eq!(
        pattern.find(&"xaaaa".chars().collect::<Vec<_>>(), 0, false),
        Some((1, 4))
    );
}

#[rstest]
fn given_an_escaped_metacharacter_when_a_pattern_finds_then_it_matches_literally() {
    let pattern = Pattern::compile(r"C\.tom").expect("escapes are part of the dialect");

    assert_eq!(
        pattern.find(&"C.toml and CXTOM".chars().collect::<Vec<_>>(), 0, false),
        Some((0, 5))
    );
}

#[rstest]
fn given_chinese_words_when_a_pattern_finds_then_ranges_count_characters() {
    let pattern = Pattern::compile("我.你").expect("a dot is part of the dialect");
    let chars: Vec<char> = "你我 him 我好你".chars().collect();

    assert_eq!(pattern.find(&chars, 0, false), Some((7, 10)));
}

#[rstest]
fn given_a_backward_search_when_a_pattern_finds_then_the_last_match_before_the_origin_is_chosen() {
    let pattern = Pattern::compile("ab").expect("a literal is part of the dialect");
    let chars: Vec<char> = "ab x ab x ab".chars().collect();

    assert_eq!(pattern.find(&chars, 9, true), Some((5, 7)));
}

#[rstest]
fn given_repeated_text_when_find_all_runs_then_every_nonoverlapping_match_is_returned() {
    let pattern = Pattern::compile("[0-9]+").expect("a class is part of the dialect");

    assert_eq!(
        pattern.find_all(&"a12b345c6".chars().collect::<Vec<_>>()),
        vec![(1, 3), (4, 7), (8, 9)]
    );
}

#[rstest]
fn given_a_pattern_that_can_match_empty_when_find_all_runs_then_the_start_still_advances() {
    let pattern = Pattern::compile("a*").expect("a quantifier is part of the dialect");

    assert_eq!(
        pattern.find_all(&['b', 'a', 'b']),
        vec![(0, 0), (1, 2), (2, 2), (3, 3)]
    );
}

#[rstest]
fn given_nested_quantifiers_when_a_pattern_is_compiled_then_an_error_is_returned() {
    assert_eq!(Pattern::compile("a**"), Err(PatternError::NestedQuantifier));
    assert_eq!(
        Pattern::compile("(a+)+"),
        Err(PatternError::NestedQuantifier)
    );
}

#[rstest]
fn given_an_atom_only_a_full_engine_knows_when_a_pattern_is_compiled_then_it_is_refused() {
    assert_eq!(Pattern::compile(r"\d"), Err(PatternError::Unsupported));
    assert_eq!(Pattern::compile(r"\1"), Err(PatternError::Unsupported));
    assert_eq!(
        Pattern::compile("[[:alpha:]]"),
        Err(PatternError::Unsupported)
    );
}

#[rstest]
fn given_an_unclosed_group_when_a_pattern_is_compiled_then_an_error_is_returned() {
    assert_eq!(Pattern::compile("(ab"), Err(PatternError::Unclosed));
    assert_eq!(Pattern::compile("[ab"), Err(PatternError::Unclosed));
    assert_eq!(Pattern::compile("ab)"), Err(PatternError::Unmatched));
}

#[rstest]
fn given_a_quantifier_without_an_atom_when_a_pattern_is_compiled_then_an_error_is_returned() {
    assert_eq!(Pattern::compile("*a"), Err(PatternError::OrphanQuantifier));
    assert_eq!(Pattern::compile("a|?"), Err(PatternError::OrphanQuantifier));
}

#[rstest]
fn given_an_empty_pattern_when_it_is_compiled_then_nothing_is_found() {
    let pattern = Pattern::compile("").expect("an empty pattern still compiles");

    assert_eq!(pattern.find(&['a', 'b'], 0, false), None);
    assert!(pattern.find_all(&['a', 'b']).is_empty());
}
