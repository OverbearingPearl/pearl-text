//! Stories of the plain field that can answer a question. It types without
//! a mode, but undo, a clipboard of one string and find/replace still work.

use pearl_text::{Buffer, Command, Key, Outcome, Plain, plain};

fn press(editor: &mut Plain, buffer: &mut Buffer, killed: &mut String, key: Key) -> Outcome {
    editor.handle(key, buffer, &plain(), killed)
}

#[test]
fn given_a_host_bound_enter_and_escape_when_they_arrive_then_the_field_hands_them_on() {
    let mut editor = Plain::new();
    let mut buffer = Buffer::new("words");
    let mut killed = String::new();
    let map = plain().bind(Key::enter(), Command::Submit);

    assert_eq!(
        editor.handle(Key::enter(), &mut buffer, &map, &mut killed),
        Outcome::Host(Command::Submit)
    );
    assert_eq!(
        editor.handle(Key::escape(), &mut buffer, &map, &mut killed),
        Outcome::Host(Command::Cancel)
    );
}

#[test]
fn given_typed_words_when_undo_and_redo_arrive_then_the_words_go_back_and_forward() {
    let mut plain = Plain::new();
    let mut buffer = Buffer::new("");
    let mut killed = String::new();

    assert_eq!(
        press(&mut plain, &mut buffer, &mut killed, Key::ch('a')),
        Outcome::Handled
    );
    assert_eq!(
        press(&mut plain, &mut buffer, &mut killed, Key::ch('b')),
        Outcome::Handled
    );
    assert_eq!(buffer.text(), "ab");

    press(&mut plain, &mut buffer, &mut killed, Key::ch('z').ctrl());
    assert_eq!(buffer.text(), "a", "undo did not take the last letter");
    press(&mut plain, &mut buffer, &mut killed, Key::ch('y').ctrl());
    assert_eq!(buffer.text(), "ab", "redo did not put the letter back");
}

#[test]
fn given_a_draft_when_select_all_copy_and_paste_arrive_then_the_words_are_copied() {
    let mut plain = Plain::new();
    let mut buffer = Buffer::new("hello field");
    let mut killed = String::new();

    press(&mut plain, &mut buffer, &mut killed, Key::ch('a').ctrl());
    assert_eq!(buffer.selection(), Some((0, 11)), "all was not marked");
    press(&mut plain, &mut buffer, &mut killed, Key::ch('c').ctrl());
    assert_eq!(killed, "hello field", "copy left the ring empty");
    press(&mut plain, &mut buffer, &mut killed, Key::ch('v').ctrl());
    assert_eq!(
        buffer.text(),
        "hello field",
        "paste did not put the copy back"
    );
}

#[test]
fn given_a_draft_when_select_all_cut_and_paste_arrive_then_the_words_move() {
    let mut plain = Plain::new();
    let mut buffer = Buffer::new("take me");
    let mut killed = String::new();

    press(&mut plain, &mut buffer, &mut killed, Key::ch('a').ctrl());
    press(&mut plain, &mut buffer, &mut killed, Key::ch('x').ctrl());
    assert_eq!(buffer.text(), "", "cut did not take the words");
    assert_eq!(killed, "take me");
    press(&mut plain, &mut buffer, &mut killed, Key::ch('v').ctrl());
    assert_eq!(
        buffer.text(),
        "take me",
        "paste did not restore the cut words"
    );
}

#[test]
fn given_a_query_when_letters_arrive_then_the_caret_lands_on_the_match() {
    let mut plain = Plain::new();
    let mut buffer = Buffer::new("one shape two");
    let mut killed = String::new();
    buffer.set_caret(0);

    press(&mut plain, &mut buffer, &mut killed, Key::ch('f').ctrl());
    for c in "shape".chars() {
        press(&mut plain, &mut buffer, &mut killed, Key::ch(c));
    }
    assert_eq!(buffer.caret(), 4, "the caret did not follow the match");
    assert_eq!(plain.query().map(|q| q.text()), Some("shape"));

    press(&mut plain, &mut buffer, &mut killed, Key::escape());
    assert_eq!(buffer.caret(), 0, "cancel did not put the caret back");
    assert!(plain.query().is_none(), "cancel left the question open");
}

#[test]
fn given_a_replacement_when_replace_all_arrives_then_every_match_is_written() {
    let mut plain = Plain::new();
    let mut buffer = Buffer::new("cat dog cat");
    let mut killed = String::new();
    buffer.set_caret(0);

    press(&mut plain, &mut buffer, &mut killed, Key::ch('r').ctrl());
    for c in "cat".chars() {
        press(&mut plain, &mut buffer, &mut killed, Key::ch(c));
    }
    press(&mut plain, &mut buffer, &mut killed, Key::tab());
    for c in "dog".chars() {
        press(&mut plain, &mut buffer, &mut killed, Key::ch(c));
    }
    press(&mut plain, &mut buffer, &mut killed, Key::enter());
    press(&mut plain, &mut buffer, &mut killed, Key::ch('!'));

    assert_eq!(buffer.text(), "dog dog dog");
    assert!(
        plain.query().is_none(),
        "replace all left the question open"
    );
}

#[test]
fn given_a_replacement_when_only_one_match_is_answered_then_the_rest_stay() {
    let mut plain = Plain::new();
    let mut buffer = Buffer::new("cat cat");
    let mut killed = String::new();
    buffer.set_caret(0);

    press(&mut plain, &mut buffer, &mut killed, Key::ch('r').ctrl());
    for c in "cat".chars() {
        press(&mut plain, &mut buffer, &mut killed, Key::ch(c));
    }
    press(&mut plain, &mut buffer, &mut killed, Key::tab());
    press(&mut plain, &mut buffer, &mut killed, Key::ch('d'));
    press(&mut plain, &mut buffer, &mut killed, Key::enter());
    press(&mut plain, &mut buffer, &mut killed, Key::ch('n'));
    press(&mut plain, &mut buffer, &mut killed, Key::ch('y'));

    assert_eq!(buffer.text(), "cat d");
    assert!(
        plain.query().is_none(),
        "the last answer left the question open"
    );
}

#[test]
fn given_a_pattern_query_when_it_is_typed_then_the_lite_dialect_matches() {
    let mut plain = Plain::new();
    let mut buffer = Buffer::new("cat cot");
    let mut killed = String::new();
    buffer.set_caret(0);

    press(&mut plain, &mut buffer, &mut killed, Key::ch('f').ctrl());
    for c in "\\vc.t".chars() {
        press(&mut plain, &mut buffer, &mut killed, Key::ch(c));
    }
    assert_eq!(buffer.caret(), 0, "the pattern did not land on cat");

    press(&mut plain, &mut buffer, &mut killed, Key::ch('f').ctrl());
    assert_eq!(buffer.caret(), 4, "the next match was not found");
}

#[test]
fn given_a_plain_field_with_a_draft_when_c_g_arrives_then_the_host_is_asked_for_the_external_editor()
 {
    let mut editor = Plain::new();
    let mut buffer = Buffer::new("words to edit");
    let mut killed = String::new();

    let outcome = editor.handle(Key::ch('g').ctrl(), &mut buffer, &plain(), &mut killed);

    assert_eq!(
        outcome,
        Outcome::Host(Command::ExternalEditor),
        "C-g did not reach the host"
    );
    assert_eq!(buffer.text(), "words to edit");
}

#[test]
fn given_a_query_is_open_when_c_g_arrives_then_it_still_cancels_and_asks_nothing_of_the_host() {
    let mut editor = Plain::new();
    let mut buffer = Buffer::new("one shape two");
    let mut killed = String::new();
    buffer.set_caret(0);

    press(&mut editor, &mut buffer, &mut killed, Key::ch('f').ctrl());
    for c in "shape".chars() {
        press(&mut editor, &mut buffer, &mut killed, Key::ch(c));
    }
    let outcome = press(&mut editor, &mut buffer, &mut killed, Key::ch('g').ctrl());

    assert_eq!(
        outcome,
        Outcome::Handled,
        "C-g inside a question left the field for the host"
    );
    assert!(editor.query().is_none(), "C-g did not close the question");
    assert_eq!(buffer.caret(), 0, "C-g did not put the caret back");
}
