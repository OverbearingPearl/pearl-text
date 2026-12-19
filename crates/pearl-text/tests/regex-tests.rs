//! Stories of the lite pattern language: one dialect for every editor style,
//! with no dependency, no magic modes and no general regex engine behind it.

use pearl_text::{Needle, Pattern, PatternError, ReplacementStyle, expand_replacement};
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
    assert_eq!(Pattern::compile(r"\1"), Err(PatternError::Unsupported));
    assert_eq!(Pattern::compile(r"\p{L}"), Err(PatternError::Unsupported));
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

#[rstest]
fn given_a_word_class_when_it_searches_then_letters_digits_and_underscore_match() {
    let pattern = Pattern::compile(r"(\w+)").expect("a word class is part of the dialect");
    let chars: Vec<char> = "中文 ab_1 --".chars().collect();
    assert_eq!(pattern.find_all(&chars), vec![(0, 2), (3, 7)]);
}

#[rstest]
fn given_a_digit_class_when_it_searches_then_only_digits_match() {
    let pattern = Pattern::compile(r"\d+").expect("a digit class is part of the dialect");
    let chars: Vec<char> = "a12b345".chars().collect();
    assert_eq!(pattern.find_all(&chars), vec![(1, 3), (4, 7)]);
}

#[rstest]
fn given_a_space_class_when_it_searches_then_whitespace_matches() {
    let pattern = Pattern::compile(r"\s+").expect("a space class is part of the dialect");
    let chars: Vec<char> = "a \t b\nc".chars().collect();
    assert_eq!(pattern.find_all(&chars), vec![(1, 4), (5, 6)]);
}

#[rstest]
fn given_a_negated_shorthand_when_it_searches_then_the_other_characters_match() {
    let pattern = Pattern::compile(r"\D+").expect("a negated shorthand is part of the dialect");
    let chars: Vec<char> = "a12b".chars().collect();
    assert_eq!(pattern.find_all(&chars), vec![(0, 1), (3, 4)]);
}

#[rstest]
fn given_a_word_boundary_when_it_searches_then_only_the_edges_of_words_match() {
    let pattern = Pattern::compile(r"\bcat\b").expect("a boundary is part of the dialect");
    let chars: Vec<char> = "cat scatter cat.\n".chars().collect();
    assert_eq!(pattern.find_all(&chars), vec![(0, 3), (12, 15)]);
}

#[rstest]
fn given_a_non_boundary_when_it_searches_then_only_the_middle_of_a_word_matches() {
    let pattern = Pattern::compile(r"\Bcat").expect("a non-boundary is part of the dialect");
    let chars: Vec<char> = "cat scatter".chars().collect();
    assert_eq!(pattern.find_all(&chars), vec![(5, 8)]);
}

#[rstest]
fn given_a_shorthand_inside_a_class_when_it_searches_then_it_is_part_of_the_class() {
    let pattern =
        Pattern::compile(r"[\w-]+").expect("a shorthand in a class is part of the dialect");
    let chars: Vec<char> = "a-b c_d".chars().collect();
    assert_eq!(pattern.find_all(&chars), vec![(0, 3), (4, 7)]);
}

#[rstest]
fn given_a_pattern_with_groups_when_it_matches_then_the_captures_are_kept() {
    let pattern = Pattern::compile(r"(\w+)-(\d+)").expect("groups are part of the dialect");
    let chars: Vec<char> = "ab-12 cd-3".chars().collect();
    let found = pattern.find_all_matches(&chars);
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].range(), (0, 5));
    assert_eq!(found[0].group(0), Some((0, 5)));
    assert_eq!(found[0].group(1), Some((0, 2)));
    assert_eq!(found[0].group(2), Some((3, 5)));
    assert_eq!(found[1].group(1), Some((6, 8)));
    assert_eq!(found[1].group(2), Some((9, 10)));
}

#[rstest]
fn given_a_case_switch_when_a_pattern_matches_then_case_is_folded_or_kept() {
    let folded = Pattern::compile(r"\cfoo").expect("a case switch is part of the dialect");
    let chars: Vec<char> = "FOO foo".chars().collect();
    assert_eq!(folded.find_all(&chars), vec![(0, 3), (4, 7)]);
    let sensitive = Pattern::compile(r"\Cfoo").expect("a case switch is part of the dialect");
    assert_eq!(sensitive.find_all(&chars), vec![(4, 7)]);
    let default_folded = Pattern::compile_with("foo", true).expect("the compile option folds case");
    assert_eq!(default_folded.find_all(&chars), vec![(0, 3), (4, 7)]);
}

#[rstest]
fn given_groups_when_a_vim_replacement_expands_then_the_whole_match_and_groups_appear() {
    let pattern = Pattern::compile(r"(\w+)-(\d+)").expect("groups are part of the dialect");
    let chars: Vec<char> = "ab-12".chars().collect();
    let found = pattern.find_match(&chars, 0, false).expect("a match");
    let words = expand_replacement(r"<\2|\1>&", &chars, &found, ReplacementStyle::Vim);
    assert_eq!(words, "<12|ab>ab-12");
}

#[rstest]
fn given_groups_when_an_emacs_replacement_expands_then_escaped_ampersand_is_the_whole_match() {
    let pattern = Pattern::compile(r"(\w+)-(\d+)").expect("groups are part of the dialect");
    let chars: Vec<char> = "ab-12".chars().collect();
    let found = pattern.find_match(&chars, 0, false).expect("a match");
    let words = expand_replacement(r"<\2|\1>\&", &chars, &found, ReplacementStyle::Emacs);
    assert_eq!(words, "<12|ab>ab-12");
}

#[rstest]
fn given_case_controls_when_a_replacement_expands_then_they_change_the_case_it_writes() {
    let pattern = Pattern::compile(r"(\w+)").expect("groups are part of the dialect");
    let chars: Vec<char> = "hello".chars().collect();
    let found = pattern.find_match(&chars, 0, false).expect("a match");
    assert_eq!(
        expand_replacement(r"\U\1\E", &chars, &found, ReplacementStyle::Emacs),
        "HELLO"
    );
    assert_eq!(
        expand_replacement(r"\u\1", &chars, &found, ReplacementStyle::Vim),
        "Hello"
    );
}

#[rstest]
fn given_a_needle_with_case_folding_when_it_searches_then_literal_words_fold() {
    let needle = Needle::of_with("Hello", true);
    let chars: Vec<char> = "say HELLO now".chars().collect();
    assert_eq!(needle.find_all(&chars), vec![(4, 9)]);
}
