//! Stories of the plain table: a field with no modes behind it.
//!
//! `plain()` is what a host uses when it wants a text field and not an editor,
//! and a host may still bind a verb that takes words out of the field. What
//! comes out has to be able to come back, which means the ring outlives one
//! keypress.

use pearl_gwt::gwt;
use pearl_text::{Buffer, Command, Key, Outcome, plain, plain_handle};

#[test]
fn given_a_plain_field_that_binds_kill_and_yank_when_a_line_is_killed_and_yanked_then_the_words_come_back()
 {
    let map = plain()
        .bind(Key::ch('k').ctrl(), Command::KillToLineEnd)
        .bind(Key::ch('y').ctrl(), Command::Yank);
    // A buffer opens with the caret at the end, where a kill to the line's end
    // has nothing left to take; the story wants the whole line.
    let mut buffer = Buffer::new("keep these words");
    buffer.set_caret(0);
    let mut killed = String::new();

    let killed_outcome = plain_handle(Key::ch('k').ctrl(), &mut buffer, &map, &mut killed);
    assert_eq!(killed_outcome, Outcome::Handled, "the kill did nothing");
    assert_eq!(buffer.text(), "", "the line was not taken away");
    assert_eq!(
        killed, "keep these words",
        "the ring does not hold what the kill took"
    );

    let yanked = plain_handle(Key::ch('y').ctrl(), &mut buffer, &map, &mut killed);
    assert_eq!(yanked, Outcome::Handled, "the yank did nothing");
    assert_eq!(
        buffer.text(),
        "keep these words",
        "the words the ring held did not come back"
    );
}

#[test]
fn given_a_plain_field_and_an_empty_ring_when_yank_is_pressed_then_nothing_happens() {
    let map = plain().bind(Key::ch('y').ctrl(), Command::Yank);
    let mut buffer = Buffer::new("keep these words");
    let mut killed = String::new();

    let outcome = plain_handle(Key::ch('y').ctrl(), &mut buffer, &map, &mut killed);

    assert_eq!(outcome, Outcome::Ignored);
    assert_eq!(buffer.text(), "keep these words");
}

gwt! {
    given "a plain field holding a draft"
    when "C-g arrives"
    then "the field asks the host for the external editor and writes nothing itself" {
        let map = plain();
        let mut buffer = Buffer::new("words to edit");
        let mut killed = String::new();

        let outcome = plain_handle(Key::ch('g').ctrl(), &mut buffer, &map, &mut killed);

        assert_eq!(
            outcome,
            Outcome::Host(Command::ExternalEditor),
            "the field did not hand the draft to the host"
        );
        assert_eq!(
            buffer.text(),
            "words to edit",
            "the field changed the words instead of asking the host"
        );
    }
}
