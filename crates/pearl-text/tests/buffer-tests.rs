//! Stories of the buffer: where the words are and where the caret stands.
//!
//! These are unit stories in the crate the words live in, because a caret is
//! a fact about the text and not about a screen: the surface's stories about
//! rows and hints are in `pearl-tui`.

use pearl_text::{
    Buffer, Code, Command, Encoding, Key, KeyMap, Outcome, word_end, word_span, word_start,
};
use rstest::rstest;

#[rstest]
fn given_a_final_break_when_moving_down_then_the_empty_line_is_reachable() {
    let mut buffer = Buffer::new("猫🦀\n");
    buffer.set_caret(1);
    buffer.toggle_mark();
    buffer.down();
    assert_eq!(buffer.selection(), Some((1, 3)));
}

#[rstest]
fn given_a_trailing_empty_line_when_moving_to_its_end_then_the_caret_stays() {
    let mut buffer = Buffer::new("猫\n");
    buffer.line_end();
    assert_eq!(buffer.caret(), 2);
}

#[rstest]
fn given_unicode_spaces_when_moving_by_word_then_the_mark_stays_put() {
    let mut buffer = Buffer::new("猫　 🦀");
    buffer.first();
    buffer.toggle_mark();
    buffer.word_right();
    assert_eq!(buffer.selection(), Some((0, 1)));
}

#[rstest]
fn given_a_run_of_han_when_moving_back_by_word_then_the_run_is_one_word() {
    let mut buffer = Buffer::new("任务队列");
    buffer.last();
    buffer.word_left();
    assert_eq!(buffer.caret(), 0, "a run of Han went back one character");
}

#[rstest]
fn given_a_run_of_han_when_moving_forward_by_word_then_the_run_is_one_word() {
    let mut buffer = Buffer::new("任务队列");
    buffer.first();
    buffer.word_right();
    assert_eq!(buffer.caret(), 4, "a run of Han went forward as one word");
}

#[rstest]
fn given_mixed_han_and_latin_when_moving_back_by_word_then_the_scripts_stay_apart() {
    let mut buffer = Buffer::new("用rust写代码");
    buffer.last();
    buffer.word_left();
    assert_eq!(
        buffer.caret(),
        5,
        "the Han run after the Latin did not stand alone"
    );
    buffer.word_left();
    assert_eq!(
        buffer.caret(),
        1,
        "the Latin run was not one word inside the Han"
    );
    buffer.word_left();
    assert_eq!(buffer.caret(), 0, "the Han character did not stand alone");
}

#[rstest]
fn given_mixed_han_and_latin_when_moving_forward_by_word_then_each_script_is_a_word() {
    let mut buffer = Buffer::new("用rust写代码");
    buffer.first();
    buffer.word_right();
    assert_eq!(
        buffer.caret(),
        1,
        "the Han character swallowed the Latin run"
    );
    buffer.word_right();
    assert_eq!(
        buffer.caret(),
        5,
        "the Latin run did not stop at the next script"
    );
    buffer.word_right();
    assert_eq!(buffer.caret(), 8, "the Han run was not one word");
}

#[rstest]
fn given_han_punctuation_when_moving_back_by_word_then_the_punctuation_is_skipped() {
    let mut buffer = Buffer::new("你好，世界。");
    buffer.last();
    buffer.word_left();
    assert_eq!(
        buffer.caret(),
        3,
        "the full stop was not crossed with the word"
    );
    buffer.word_left();
    assert_eq!(buffer.caret(), 0, "the whole run of Han went back at once");
}

#[rstest]
fn given_han_punctuation_when_moving_forward_by_word_then_the_punctuation_is_skipped() {
    let mut buffer = Buffer::new("你好，世界。");
    buffer.first();
    buffer.word_right();
    assert_eq!(buffer.caret(), 2, "the word did not stop before the comma");
    buffer.word_right();
    assert_eq!(buffer.caret(), 5, "the comma was a stop of its own");
}

#[rstest]
fn given_a_word_when_moving_forward_by_word_then_the_blanks_behind_it_stay() {
    let mut buffer = Buffer::new("one two");
    buffer.first();
    buffer.word_right();
    assert_eq!(buffer.caret(), 3, "the space was taken with the word");
    buffer.word_right();
    assert_eq!(buffer.caret(), 7, "the second word went past the buffer");
}

#[rstest]
fn given_a_han_sentence_when_killing_a_word_then_the_han_run_goes() {
    let mut buffer = Buffer::new("你好，世界。");
    buffer.first();
    let killed = buffer.kill_word(true);
    assert_eq!(killed, "你好", "a whole sentence was killed as one word");
    assert_eq!(buffer.text(), "，世界。");
}

#[rstest]
fn given_a_han_sentence_when_killing_a_word_from_the_punctuation_then_the_next_word_goes() {
    let mut buffer = Buffer::new("你好，世界。");
    buffer.set_caret(2);
    let killed = buffer.kill_word(true);
    assert_eq!(killed, "，世界", "the punctuation was left behind");
    assert_eq!(buffer.text(), "你好。");
}

#[rstest]
fn given_a_han_sentence_when_killing_backward_a_word_then_the_word_and_the_mark_go() {
    let mut buffer = Buffer::new("你好，世界。");
    buffer.last();
    let killed = buffer.kill_word(false);
    assert_eq!(killed, "世界。", "the full stop was left behind");
    assert_eq!(buffer.text(), "你好，");
}

#[rstest]
fn given_a_han_run_when_killing_backward_twice_then_the_whole_run_goes_at_once() {
    let mut buffer = Buffer::new("任务队列");
    buffer.last();
    assert_eq!(buffer.kill_word(false), "任务队列");
    assert_eq!(buffer.kill_word(false), "");
    assert_eq!(buffer.text(), "");
}

#[rstest]
fn given_a_han_run_when_copying_the_word_then_the_whole_run_is_copied() {
    let mut buffer = Buffer::new("任务队列");
    buffer.first();
    assert_eq!(buffer.copy_word(), "任务队列");
}

#[rstest]
fn given_a_latin_and_han_sentence_when_copying_the_word_then_the_punctuation_comes_along() {
    let mut buffer = Buffer::new("你好，世界。");
    buffer.set_caret(2);
    assert_eq!(buffer.copy_word(), "，世界");
}

#[rstest]
fn given_a_run_of_kana_when_moving_forward_by_word_then_katakana_splits_off_hiragana() {
    let chars: Vec<char> = "かなカナ".chars().collect();
    assert_eq!(word_end(&chars, 0), 2, "hiragana and katakana ran together");
    assert_eq!(word_start(&chars, 4), 2, "the katakana did not stand alone");
}

#[rstest]
fn given_katakana_before_hiragana_when_moving_forward_by_word_then_the_run_is_one_word() {
    let chars: Vec<char> = "カナかな".chars().collect();
    assert_eq!(
        word_end(&chars, 0),
        4,
        "the step from katakana into hiragana is a boundary"
    );
}

#[rstest]
fn given_han_before_kana_when_the_word_is_read_then_the_kana_stays_with_the_han() {
    let chars: Vec<char> = "你かな".chars().collect();
    assert_eq!(word_span(&chars, 0), Some((0, 3)));
}

#[rstest]
fn given_han_before_hangul_when_the_word_is_read_then_the_scripts_part() {
    let chars: Vec<char> = "你한".chars().collect();
    assert_eq!(word_span(&chars, 0), Some((0, 1)));
    assert_eq!(word_span(&chars, 1), Some((1, 2)));
}

#[rstest]
fn given_an_underscore_between_letters_when_the_word_is_read_then_it_is_not_a_word_char() {
    let chars: Vec<char> = "a_b".chars().collect();
    assert_eq!(word_span(&chars, 0), Some((0, 1)));
    assert_eq!(word_start(&chars, 3), 2);
}

#[rstest]
fn given_a_mark_that_combines_when_the_word_is_read_then_it_stays_with_its_base() {
    let chars: Vec<char> = "a\u{301}b".chars().collect();
    assert_eq!(word_span(&chars, 0), Some((0, 3)));
}

#[rstest]
fn given_a_digit_run_before_han_when_moving_by_word_then_the_scripts_part() {
    let mut buffer = Buffer::new("2001年");
    buffer.last();
    buffer.word_left();
    assert_eq!(
        buffer.caret(),
        4,
        "the year and the Han character were one word"
    );
    buffer.word_left();
    assert_eq!(buffer.caret(), 0, "the digits were not one word");
}

#[rstest]
fn given_a_buffer_when_a_character_is_typed_then_it_lands_at_the_caret() {
    let mut buffer = Buffer::new("hello world");
    buffer.set_caret(5);
    buffer.insert(",");
    assert_eq!(buffer.text(), "hello, world");
    assert_eq!(
        buffer.caret(),
        6,
        "the caret did not follow the character it typed"
    );
}

#[rstest]
fn given_chinese_words_when_the_caret_moves_then_it_counts_characters_not_bytes() {
    let mut buffer = Buffer::new("任务队列");
    buffer.set_caret(2);
    assert_eq!(buffer.caret(), 2);
    buffer.insert("的");
    assert_eq!(buffer.text(), "任务的队列");
    assert_eq!(buffer.caret(), 3);
    buffer.backspace();
    assert_eq!(
        buffer.text(),
        "任务队列",
        "a backspace ate half a character"
    );
    assert_eq!(buffer.caret(), 2);
}

#[rstest]
fn given_a_reversed_unicode_selection_when_replaced_then_the_caret_counts_scalars() {
    let mut buffer = Buffer::new("é中🙂尾");
    buffer.set_caret(1);
    buffer.set_mark(3);
    buffer.insert("e\u{301}🦀");
    assert_eq!(buffer.text(), "ée\u{301}🦀尾");
    assert_eq!((buffer.caret(), buffer.len_chars()), (4, 5));
    assert_eq!(buffer.mark(), None);
}

#[rstest]
fn given_a_combining_mark_before_an_emoji_when_backspacing_then_only_the_mark_goes() {
    let mut buffer = Buffer::new("中e\u{301}🙂尾");
    buffer.left();
    buffer.left();
    buffer.backspace();
    assert_eq!(buffer.text(), "中e🙂尾");
    assert_eq!((buffer.caret(), buffer.len_chars()), (2, 4));
}

#[rstest]
fn given_a_redone_line_opening_when_deleting_then_the_break_goes_before_the_emoji() {
    let mut buffer = Buffer::new("中🙂");
    buffer.set_caret(1);
    buffer.open_line();
    buffer.undo();
    buffer.redo();
    buffer.delete();
    assert_eq!(buffer.text(), "中🙂");
    assert_eq!((buffer.caret(), buffer.len_chars()), (1, 2));
}

#[rstest]
fn given_an_undone_unicode_cut_when_typing_then_text_lands_at_the_old_boundary() {
    let mut buffer = Buffer::new("é中🙂尾");
    buffer.set_caret(3);
    buffer.cut(0, usize::MAX);
    buffer.undo();
    buffer.insert("!");
    assert_eq!(buffer.text(), "é中🙂!尾");
    assert_eq!((buffer.caret(), buffer.len_chars()), (4, 5));
}

#[rstest]
fn given_transposed_characters_of_different_widths_when_typing_then_text_follows_both() {
    let mut buffer = Buffer::new("中a🙂尾");
    buffer.set_caret(2);
    buffer.transpose();
    buffer.insert("!");
    assert_eq!(buffer.text(), "中🙂a!尾");
    assert_eq!((buffer.caret(), buffer.len_chars()), (4, 5));
}

#[rstest]
fn given_a_selection_when_text_is_typed_then_the_selection_is_replaced() {
    let mut buffer = Buffer::new("one two three");
    buffer.set_caret(4);
    buffer.toggle_mark();
    buffer.right();
    buffer.right();
    buffer.right();
    assert_eq!(
        buffer.selection(),
        Some((4, 7)),
        "the motion did not extend the mark"
    );
    buffer.insert("TWO");
    assert_eq!(buffer.text(), "one TWO three");
}

#[rstest]
fn given_a_buffer_with_two_lines_when_the_caret_moves_up_then_it_keeps_its_column() {
    let mut buffer = Buffer::new("first line\nsecond");
    buffer.set_caret(13); // "second": its third character
    buffer.up();
    assert_eq!(buffer.caret(), 2, "the caret lost its column going up");
}

#[rstest]
fn given_an_edit_when_it_is_undone_then_the_words_and_the_caret_come_back() {
    let mut buffer = Buffer::new("one");
    buffer.insert(" and two");
    buffer.undo();
    assert_eq!(buffer.text(), "one");
    assert_eq!(
        buffer.caret(),
        3,
        "undo left the caret where the edit had put it"
    );
}

#[rstest]
fn given_a_reversed_replacement_when_undone_then_the_old_caret_returns_without_a_mark() {
    let mut buffer = Buffer::new("é中🙂尾");
    buffer.set_caret(1);
    buffer.set_mark(3);
    buffer.insert("e\u{301}🦀");
    buffer.last();
    buffer.toggle_mark();
    buffer.undo();
    assert_eq!(buffer.text(), "é中🙂尾");
    assert_eq!(
        (buffer.caret(), buffer.len_chars(), buffer.mark()),
        (1, 4, None)
    );
}

#[rstest]
fn given_motion_before_undo_when_redone_then_the_caret_returns_to_where_it_left() {
    let mut buffer = Buffer::new("中尾");
    buffer.left();
    buffer.insert("🙂");
    buffer.first();
    buffer.undo();
    buffer.last();
    buffer.toggle_mark();
    buffer.redo();
    assert_eq!(buffer.text(), "中🙂尾");
    assert_eq!(
        (buffer.caret(), buffer.len_chars(), buffer.mark()),
        (0, 3, None)
    );
}

#[rstest]
fn given_an_open_line_and_swap_after_undo_when_redone_then_the_waiting_draft_returns() {
    let mut buffer = Buffer::new("中a🙂");
    buffer.insert("尾");
    buffer.undo();
    buffer.transpose();
    buffer.first();
    buffer.open_line();
    buffer.redo();
    assert_eq!(buffer.text(), "中a🙂尾");
    assert_eq!((buffer.caret(), buffer.len_chars()), (4, 4));
}

#[rstest]
fn given_a_redo_over_a_line_opening_when_undone_then_the_open_line_returns() {
    let mut buffer = Buffer::new("中🙂");
    buffer.backspace();
    buffer.undo();
    buffer.left();
    buffer.open_line();
    buffer.redo();
    buffer.undo();
    assert_eq!(buffer.text(), "中\n🙂");
    assert_eq!((buffer.caret(), buffer.len_chars()), (1, 3));
}

#[rstest]
fn given_two_ways_to_replace_a_word_when_compared_then_the_same_history_is_equal() {
    let mut whole = Buffer::new("cat");
    let mut suffix = whole.clone();
    whole.set_mark(0);
    whole.insert("car");
    suffix.set_mark(2);
    suffix.insert("r");
    assert_eq!(whole, suffix);
}

#[rstest]
fn given_a_thousand_and_one_insertions_when_undo_runs_out_then_the_first_remains() {
    let mut buffer = Buffer::default();
    for _ in 0..1001 {
        buffer.insert("🙂");
    }
    for _ in 0..1000 {
        buffer.undo();
    }
    buffer.undo();
    assert_eq!(buffer.text(), "🙂");
    assert_eq!(buffer.caret(), 1);
}

#[rstest]
fn given_edits_in_one_group_when_undo_arrives_then_the_whole_group_returns() {
    let mut buffer = Buffer::new("start");
    buffer.set_caret(5);
    buffer.begin_group();
    buffer.insert(" one");
    buffer.insert(" two");
    buffer.insert(" three");
    buffer.end_group();
    assert_eq!(buffer.text(), "start one two three");
    buffer.undo();
    assert_eq!(buffer.text(), "start");
    assert_eq!(
        buffer.caret(),
        5,
        "the caret returns to where the group began"
    );
}

#[rstest]
fn given_two_separate_groups_when_undo_arrives_then_only_the_newer_returns() {
    let mut buffer = Buffer::new("base");
    buffer.set_caret(4);
    buffer.begin_group();
    buffer.insert(" one");
    buffer.end_group();
    buffer.begin_group();
    buffer.cut(4, 8);
    buffer.end_group();
    buffer.undo();
    assert_eq!(buffer.text(), "base one");
    buffer.undo();
    assert_eq!(buffer.text(), "base");
}

#[rstest]
fn given_a_group_when_it_is_undone_then_its_caret_matches_one_step() {
    let mut buffer = Buffer::new("ab");
    buffer.set_caret(1);
    buffer.begin_group();
    buffer.insert("X");
    buffer.insert("Y");
    buffer.end_group();
    assert_eq!(buffer.text(), "aXYb");
    buffer.undo();
    assert_eq!(buffer.text(), "ab");
    assert_eq!(buffer.caret(), 1);
}

#[rstest]
fn given_a_revision_when_the_words_change_then_it_moves() {
    let mut buffer = Buffer::new("one");
    let first = buffer.revision();
    buffer.set_caret(0);
    assert_eq!(buffer.revision(), first, "moving the caret is not an edit");
    buffer.insert("x");
    assert_ne!(buffer.revision(), first);
    let second = buffer.revision();
    buffer.undo();
    assert_ne!(buffer.revision(), second, "undo is a change too");
}

#[rstest]
fn given_a_line_when_it_is_killed_then_the_words_come_back_and_the_line_is_gone() {
    let mut buffer = Buffer::new("keep this\ntake this\nand this");
    buffer.set_caret(10);
    let killed = buffer.kill_to_end();
    assert_eq!(killed, "take this");
    assert_eq!(buffer.text(), "keep this\n\nand this");
}

#[rstest]
fn given_a_table_when_a_key_is_bound_twice_then_the_later_binding_wins() {
    let map = KeyMap::new()
        .bind(Key::enter(), Command::Break)
        .bind(Key::enter(), Command::Submit);
    assert_eq!(map.on(Key::enter()), Some(Command::Submit));
}

#[rstest]
fn given_a_plain_buffer_when_an_arrow_arrives_then_the_caret_moves_one_character() {
    let mut map = pearl_text::plain();
    let mut buffer = Buffer::new("ab");
    let mut killed = String::new();
    let outcome = map
        .on(Key::new(Code::Left))
        .map(|command| pearl_text::execute(command, &mut buffer, &mut killed).expect("a command"));
    assert_eq!(outcome, Some(Outcome::Handled));
    assert_eq!(buffer.caret(), 1);
    map = map.bind(Key::new(Code::Left), Command::Cancel);
    assert_eq!(map.on(Key::new(Code::Left)), Some(Command::Cancel));
}

#[rstest]
fn given_a_table_with_control_j_when_it_is_read_on_a_plain_terminal_then_the_key_is_reported() {
    let map = KeyMap::new().bind(Key::ch('j').ctrl(), Command::Break);
    let missing = map.unreachable(Encoding::Plain);
    assert_eq!(missing.len(), 1, "C-j was not reported: {missing:?}");
    assert_eq!(missing[0].key, Key::ch('j').ctrl());
    assert!(
        missing[0].why.contains("⏎"),
        "the reason does not say what arrives: {}",
        missing[0].why
    );
    assert!(
        map.unreachable(Encoding::Enhanced).is_empty(),
        "a terminal that can tell C-j apart still had it reported"
    );
}

#[rstest]
fn given_a_table_with_meta_and_shifted_keys_when_it_is_read_then_only_the_unreachable_ones_are_reported()
 {
    let map = KeyMap::new()
        .bind(Key::ch('f').alt(), Command::Right)
        .bind(Key::enter().shift(), Command::Break)
        .bind(Key::tab(), Command::Cancel);
    let missing = map.unreachable(Encoding::Plain);
    assert!(
        missing.is_empty(),
        "reachable keys were reported: {missing:?}"
    );
}

#[rstest]
fn given_the_shared_help_when_it_is_read_then_it_names_the_keys_every_style_answers() {
    let rows = pearl_text::help();
    let keys: Vec<&str> = rows.iter().map(|(keys, _)| *keys).collect();
    assert!(
        keys.contains(&"⏎"),
        "handing the words in is not in the help: {keys:?}"
    );
    assert!(
        keys.contains(&"Tab|␛"),
        "leaving the draft is not in the help: {keys:?}"
    );
    assert!(
        rows.iter().all(|(_, said)| !said.is_empty()),
        "a row has no sentence"
    );
}

#[rstest]
fn given_the_plain_help_when_it_is_read_then_it_names_the_chords_a_field_answers() {
    let shared = pearl_text::help();
    let rows = pearl_text::plain_help();
    let keys: Vec<&str> = rows.iter().map(|(keys, _)| *keys).collect();

    for (key, _) in shared {
        assert!(keys.contains(&key), "the plain help dropped {key:?}");
    }
    for wanted in [
        "C-z|C-y",
        "C-a",
        "C-SPC",
        "C-c|C-x|C-v",
        "C-k|C-w",
        "C-g",
        "C-f",
        "C-r",
        "Tab",
        "\\v",
    ] {
        assert!(
            keys.contains(&wanted),
            "the plain help has no {wanted:?}: {keys:?}"
        );
    }
    assert!(
        rows.iter().all(|(_, said)| !said.is_empty()),
        "a row has no sentence"
    );
    let find = rows
        .iter()
        .find(|(keys, _)| *keys == "C-f")
        .expect("no find row")
        .1;
    assert!(
        find.contains("C-f") && find.contains("C-g") && find.contains("\u{23ce}"),
        "the find row hid its in-question keys: {find}"
    );
    let replace = rows
        .iter()
        .find(|(keys, _)| *keys == "C-r")
        .expect("no replace row")
        .1;
    assert!(
        replace.contains("y/n/!/q"),
        "the replace row hid its answers: {replace}"
    );
}

#[rstest]
fn given_the_shared_help_when_the_line_break_row_is_read_then_it_names_only_enter_chords() {
    let rows = pearl_text::help();
    let (keys, _) = rows
        .iter()
        .find(|(_, said)| *said == "break the line")
        .expect("the help has no line-break row");
    assert_eq!(*keys, "S-⏎|M-⏎", "the line-break row names {keys:?}");
    assert!(
        !keys.contains("C-j"),
        "C-j cannot break a line here: {keys}"
    );
}

#[rstest]
fn given_an_edit_that_was_taken_back_when_it_is_put_forward_again_then_the_words_come_back() {
    let mut buffer = Buffer::new("one");
    buffer.insert(" and two");
    buffer.undo();
    assert_eq!(buffer.text(), "one", "the undo did not take the words back");
    buffer.redo();
    assert_eq!(buffer.text(), "one and two");
    assert_eq!(
        buffer.caret(),
        11,
        "redo left the caret where the undo had put it"
    );
}

#[rstest]
fn given_a_redo_that_waits_when_the_words_are_edited_again_then_the_waiting_edit_is_gone() {
    let mut buffer = Buffer::new("one");
    buffer.insert(" and two");
    buffer.undo();
    buffer.insert(" alone");
    buffer.redo();
    assert_eq!(
        buffer.text(),
        "one alone",
        "a redo wrote over the edit made after the undo"
    );
}

#[rstest]
fn given_a_mark_just_made_when_it_is_read_then_it_is_the_caret_and_the_selection_is_empty() {
    let mut buffer = Buffer::new("one two");
    buffer.set_caret(4);
    buffer.toggle_mark();
    assert_eq!(buffer.mark(), Some(4), "the mark was not where it was made");
    assert_eq!(
        buffer.selection(),
        None,
        "a mark that has not moved is no range yet"
    );
    buffer.right();
    assert_eq!(buffer.selection(), Some((4, 5)));
    assert_eq!(buffer.mark(), Some(4), "the anchor moved with the caret");
}

#[rstest]
fn given_words_when_searching_forward_then_the_next_match_is_found() {
    let chars: Vec<char> = "one two one two".chars().collect();
    let needle: Vec<char> = "one".chars().collect();
    assert_eq!(
        pearl_text::find(&chars, &needle, 1, false),
        Some((8, 11)),
        "a search from inside the first word wraps to the next one"
    );
}

#[rstest]
fn given_words_when_searching_backward_then_the_previous_match_is_found() {
    let chars: Vec<char> = "one two one two".chars().collect();
    let needle: Vec<char> = "one".chars().collect();
    assert_eq!(
        pearl_text::find(&chars, &needle, 10, true),
        Some((8, 11)),
        "a search back from inside the second word finds that word"
    );
    assert_eq!(
        pearl_text::find(&chars, &needle, 8, true),
        Some((0, 3)),
        "a search back from the start of the second word wraps to the first"
    );
}

#[rstest]
fn given_no_match_when_searching_then_nothing_is_found() {
    let chars: Vec<char> = "one two".chars().collect();
    let needle: Vec<char> = "zzz".chars().collect();
    assert_eq!(pearl_text::find(&chars, &needle, 0, false), None);
}

#[rstest]
fn given_an_empty_needle_when_searching_then_nothing_is_found() {
    let chars: Vec<char> = "one two".chars().collect();
    let needle: Vec<char> = Vec::new();
    assert_eq!(
        pearl_text::find(&chars, &needle, 0, false),
        None,
        "an empty query must not move the caret on every key"
    );
}

#[rstest]
fn given_chinese_when_searching_then_matches_are_counted_in_characters() {
    let chars: Vec<char> = "任务队列任务".chars().collect();
    let needle: Vec<char> = "队列".chars().collect();
    assert_eq!(
        pearl_text::find(&chars, &needle, 0, false),
        Some((2, 4)),
        "the match is a range of characters, not bytes"
    );
}

#[rstest]
fn given_a_search_query_when_its_replacement_is_read_then_there_is_none() {
    let query = pearl_text::Query::new("I-search: ", false);
    assert_eq!(query.prompt(), "I-search: ");
    assert_eq!(query.text(), "");
    assert_eq!(query.replacement(), None, "a search has no second half");
}

#[rstest]
fn given_a_substitution_query_when_both_halves_are_typed_then_they_stay_apart() {
    let mut query = pearl_text::Query::new_replace(":s/", false);
    for c in "one".chars() {
        query.push(c);
    }
    for c in "two".chars() {
        query.push_replacement(c);
    }
    query.push_replacement('!');
    query.pop_replacement();
    assert_eq!(query.text(), "one");
    assert_eq!(query.replacement(), Some("two"));
    assert!(!query.is_empty());
}

#[rstest]
fn given_a_search_query_when_replacement_keys_arrive_then_it_stays_a_search() {
    let mut query = pearl_text::Query::new("/", false);
    query.push_replacement('x');
    query.pop_replacement();
    assert_eq!(
        query.replacement(),
        None,
        "a search never grows a second half"
    );
}

#[rstest]
fn given_repeated_text_when_find_all_runs_then_every_nonoverlapping_match_is_returned() {
    let chars: Vec<char> = "one two one one".chars().collect();
    let needle: Vec<char> = "one".chars().collect();
    assert_eq!(
        pearl_text::find_all(&chars, &needle),
        vec![(0, 3), (8, 11), (12, 15)]
    );
}

#[rstest]
fn given_an_empty_needle_when_find_all_runs_then_nothing_is_returned() {
    let chars: Vec<char> = "one two".chars().collect();
    assert!(pearl_text::find_all(&chars, &[]).is_empty());
}

#[rstest]
fn given_chinese_when_find_all_runs_then_matches_are_character_ranges() {
    let chars: Vec<char> = "队列任务队列".chars().collect();
    let needle: Vec<char> = "队列".chars().collect();
    assert_eq!(pearl_text::find_all(&chars, &needle), vec![(0, 2), (4, 6)]);
}

#[rstest]
fn given_no_edit_when_chars_are_read_twice_then_the_same_snapshot_is_shared() {
    let mut buffer = Buffer::new("中🙂ab");
    let first = buffer.chars_snapshot();
    let second = buffer.chars_snapshot();
    assert!(std::rc::Rc::ptr_eq(&first, &second));
    buffer.insert("x");
    let third = buffer.chars_snapshot();
    assert!(!std::rc::Rc::ptr_eq(&first, &third));
    assert_eq!(*third, vec!['中', '🙂', 'a', 'b', 'x']);
    buffer.undo();
    let after_undo = buffer.chars_snapshot();
    assert_eq!(*after_undo, vec!['中', '🙂', 'a', 'b']);
}
