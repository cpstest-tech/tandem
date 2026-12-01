use super::*;

fn word(text: &str, start_ms: u32, end_ms: u32) -> Word {
    Word {
        text: text.into(),
        start_ms,
        end_ms,
    }
}

#[test]
fn lines_end_at_pauses_and_sentences() {
    let words = [
        word("Hello", 0, 300),
        word("there.", 350, 700),
        word("This", 800, 1000),
        word("is", 1050, 1200),
        word("it", 2000, 2200),
    ];
    assert_eq!(lines(&words), vec![0..2, 2..4, 4..5]);
}

#[test]
fn long_lines_are_broken() {
    let words: Vec<Word> = (0..30).map(|i| word("la", i * 100, i * 100 + 90)).collect();
    let found = lines(&words);
    assert_eq!(found, vec![0..12, 12..24, 24..30]);
}

#[test]
fn words_are_shifted_to_the_media_time() {
    let mut words = vec![word("a", 0, 100), word("b", 200, 400)];
    shift(&mut words, 5000);
    assert_eq!(words, vec![word("a", 5000, 5100), word("b", 5200, 5400)]);
}
