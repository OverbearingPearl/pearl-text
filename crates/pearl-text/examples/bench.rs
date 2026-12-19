//! A small repeatable timing table for the hot paths: run with
//! `cargo run --release --example bench`.

use pearl_text::{Buffer, Needle, Pattern};
use std::time::Instant;

fn main() {
    let base = "lorem ipsum 中文 dolor sit amet 12345\n";
    let text = base.repeat(300);
    let mut buffer = Buffer::new(&text);
    let chars = buffer.chars_snapshot();
    println!("draft: {} chars", chars.len());

    let literal = Needle::of("dolor");
    let start = Instant::now();
    let mut count = 0;
    for _ in 0..50 {
        count += literal.find_all(&chars).len();
    }
    println!(
        "literal find_all x50: {:?} ({count} matches)",
        start.elapsed()
    );

    let plain = Pattern::compile(r"\w+\s+\d+").expect("pattern");
    let start = Instant::now();
    let mut count = 0;
    for _ in 0..50 {
        count += plain.find_all(&chars).len();
    }
    println!(
        "pattern find_all x50: {:?} ({count} matches)",
        start.elapsed()
    );

    let grouped = Pattern::compile(r"(\w+)\s+(\d+)").expect("pattern");
    let start = Instant::now();
    let mut count = 0;
    for _ in 0..50 {
        count += grouped.find_all_matches(&chars).len();
    }
    println!(
        "grouped find_all x50: {:?} ({count} matches)",
        start.elapsed()
    );

    let start = Instant::now();
    for _ in 0..100_000 {
        let snap = buffer.chars_snapshot();
        std::hint::black_box(snap.len());
    }
    println!("snapshot x100000: {:?}", start.elapsed());

    buffer.set_caret(buffer.len_chars());
    let start = Instant::now();
    for _ in 0..5_000 {
        buffer.insert("x");
    }
    println!("insert 5000 chars: {:?}", start.elapsed());
    let start = Instant::now();
    for _ in 0..5_000 {
        buffer.undo();
    }
    println!("undo 5000 steps: {:?}", start.elapsed());
}
