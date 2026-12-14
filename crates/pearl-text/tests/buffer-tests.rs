//! Stories of the buffer: where the words are and where the caret stands.
//!
//! These are unit stories in the crate the words live in, because a caret is
//! a fact about the text and not about a screen: the surface's stories about
//! rows and hints are in `pearl-tui`.

use pearl_text::{Buffer, Code, Command, Encoding, Key, KeyMap, Outcome};
use rstest::rstest;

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
