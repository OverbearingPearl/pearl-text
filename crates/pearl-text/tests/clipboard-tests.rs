//! Clipboard stories shared by the plain field and the command table.

use pearl_text::{Buffer, Command, Key, Outcome, Plain, execute, plain, plain_handle};

#[test]
fn given_a_backward_selection_when_plain_copy_arrives_then_the_words_stay_marked() {
    let mut buffer = Buffer::new("α猫\n🦀z");
    buffer.set_caret(1);
    buffer.set_mark(4);
    let mut killed = String::from("old words");

    let outcome = plain_handle(Key::ch('c').ctrl(), &mut buffer, &plain(), &mut killed);

    assert_eq!(outcome, Outcome::Handled);
    assert_eq!(killed, "猫\n🦀");
    assert_eq!(buffer.mark(), Some(4));
    assert_eq!(buffer.caret(), 1);
}

#[test]
fn given_a_forward_selection_when_the_shared_copy_runs_then_it_lifts_the_mark() {
    let mut buffer = Buffer::new("α猫🦀z");
    buffer.set_caret(3);
    buffer.set_mark(1);
    let mut killed = String::new();

    let outcome = execute(Command::CopySelection, &mut buffer, &mut killed);

    assert_eq!(outcome, Some(Outcome::Handled));
    assert_eq!(killed, "猫🦀");
    assert_eq!(buffer.mark(), None);
    assert_eq!(buffer.caret(), 3);
}

#[test]
fn given_an_empty_clipboard_when_pasting_then_the_selection_survives() {
    let mut buffer = Buffer::new("α猫🦀z");
    buffer.set_mark(1);
    let before = buffer.clone();

    let outcome = execute(Command::PasteBefore, &mut buffer, &mut String::new());

    assert_eq!(outcome, Some(Outcome::Ignored));
    assert_eq!(buffer, before);
}

#[test]
fn given_a_backward_selection_when_pasting_then_the_caret_follows_the_new_words() {
    let mut buffer = Buffer::new("α猫\n🦀z");
    buffer.set_caret(1);
    buffer.set_mark(4);
    let mut killed = String::from("🌊é");

    let outcome = Plain::new().handle(Key::ch('v').ctrl(), &mut buffer, &plain(), &mut killed);

    assert_eq!(outcome, Outcome::Handled);
    assert_eq!(buffer.text(), "α🌊éz");
    assert_eq!(buffer.caret(), 3);
    assert_eq!(buffer.len_chars(), 4);
    assert_eq!(buffer.mark(), None);
    assert_eq!(killed, "🌊é");
}

#[test]
fn given_a_backward_selection_when_cut_then_only_the_marked_words_move() {
    let mut buffer = Buffer::new("α猫\n🦀z");
    buffer.set_caret(1);
    buffer.set_mark(4);
    let mut killed = String::from("old words");

    let outcome = execute(Command::KillSelection, &mut buffer, &mut killed);

    assert_eq!(outcome, Some(Outcome::Handled));
    assert_eq!(killed, "猫\n🦀");
    assert_eq!(buffer.text(), "αz");
    assert_eq!(buffer.caret(), 1);
    assert_eq!(buffer.mark(), None);
}

#[test]
fn given_a_line_end_when_kill_takes_nothing_then_the_clipboard_survives() {
    let mut buffer = Buffer::new("α猫");
    let mut killed = String::from("saved");

    let outcome = Plain::new().handle(Key::ch('k').ctrl(), &mut buffer, &plain(), &mut killed);

    assert_eq!(killed, "saved");
    assert_eq!(outcome, Outcome::Ignored);
}

#[test]
fn given_an_identical_paste_when_undo_arrives_then_the_previous_edit_is_undone() {
    let mut buffer = Buffer::new("α");
    buffer.insert("猫🦀");
    buffer.set_caret(1);
    buffer.set_mark(3);
    let mut killed = String::from("猫🦀");
    plain_handle(Key::ch('v').ctrl(), &mut buffer, &plain(), &mut killed);
    assert_eq!(buffer.caret(), 3);
    assert_eq!(buffer.mark(), None);

    buffer.undo();

    assert_eq!(buffer.text(), "α");
}
