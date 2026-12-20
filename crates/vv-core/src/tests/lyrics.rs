use super::*;

fn word(text: &str, start_ms: u32, end_ms: u32) -> CaptionWord {
    CaptionWord {
        text: text.to_owned(),
        start_ms,
        end_ms,
    }
}

#[test]
fn time_tags_in_every_format() {
    assert_eq!(parse_time("01:02.5"), Some(62_500));
    assert_eq!(parse_time("01:02.50"), Some(62_500));
    assert_eq!(parse_time("01:02.505"), Some(62_505));
    assert_eq!(parse_time("01:02:50"), Some(62_500));
    assert_eq!(parse_time("1:02"), Some(62_000));
    assert_eq!(parse_time("ar:Someone"), None);
    assert_eq!(parse_time("00:75.00"), None);
}

#[test]
fn lrc_lines_sorted_with_repeats_and_offset() {
    let lrc = "[ti:Song]\n[offset:+500]\n[00:10.00]First line\n[00:20.00][00:40.00]Chorus  again\n[00:30.00]\n";
    let lines = parse_lrc(lrc);
    let starts: Vec<u32> = lines.iter().map(|l| l.start_ms).collect();
    assert_eq!(starts, [9_500, 19_500, 29_500, 39_500]);
    assert_eq!(lines[1].text, "Chorus again");
    assert_eq!(lines[3].text, "Chorus again");
    assert!(lines[2].text.is_empty());
}

#[test]
fn enhanced_lrc_keeps_word_times() {
    let lines = parse_lrc("[00:12.00]Hey <00:12.50>you <00:13.00>there\n[00:14.00]Next");
    assert_eq!(lines[0].text, "Hey you there");
    assert_eq!(
        lines[0].words,
        vec![
            (12_000, "Hey".to_owned()),
            (12_500, "you".to_owned()),
            (13_000, "there".to_owned())
        ]
    );
    let words = lines_to_words(&lines);
    assert_eq!(words[2], word("there", 13_000, 14_000));
    assert_eq!(words[3].text, "Next");
    assert_eq!(words[3].start_ms, 14_000);
}

#[test]
fn plain_lines_share_their_time_and_stop_at_a_break() {
    let lines = parse_lrc("[00:01.00]one two\n[00:03.00]\n[00:10.00]three");
    let words = lines_to_words(&lines);
    assert_eq!(words.len(), 3);
    assert_eq!(words[0].start_ms, 1000);
    assert_eq!(words[1].end_ms, 3000);
    assert!(words[0].end_ms <= words[1].start_ms);
    assert_eq!(words[2].end_ms, 10_000 + LAST_LINE_MS);
}

#[test]
fn lines_land_on_the_beats() {
    let beats: Vec<u32> = (0..10).map(|i| i * 500).collect();
    let words = on_beats("a b\n\nc\nd", &beats, 2);
    let starts: Vec<(String, u32)> = words.iter().map(|w| (w.text.clone(), w.start_ms)).collect();
    assert_eq!(starts[0], ("a".to_owned(), 0));
    assert_eq!(starts[2], ("c".to_owned(), 1000));
    assert_eq!(starts[3], ("d".to_owned(), 2000));
    assert_eq!(words[1].end_ms, 1000);
}

#[test]
fn alignment_takes_sung_times_and_fills_the_gaps() {
    let sung = vec![
        word("i", 1000, 1200),
        word("wanna", 1200, 1600),
        word("dance", 1600, 2000),
        word("tonite", 3000, 3500),
    ];
    let words = align("I want to dance, all night tonight!", &sung);
    let texts: Vec<&str> = words.iter().map(|w| w.text.as_str()).collect();
    assert_eq!(
        texts,
        ["I", "want", "to", "dance,", "all", "night", "tonight!"]
    );
    assert_eq!(words[0].start_ms, 1000);
    assert_eq!(words[3].start_ms, 1600);
    assert_eq!(words[6].start_ms, 3000);
    assert!(words[4].start_ms >= 2000 && words[5].end_ms <= 3000);
    for pair in words.windows(2) {
        assert!(pair[0].start_ms <= pair[1].start_ms, "{pair:?}");
    }
}

#[test]
fn alignment_needs_both_sides() {
    assert!(align("", &[word("x", 0, 10)]).is_empty());
    assert!(align("words", &[]).is_empty());
}

#[test]
fn normalize_folds_case_accents_and_punctuation() {
    assert_eq!(normalize("Perché?"), "perche");
    assert_eq!(edit_distance("tonite", "tonight"), 3);
    assert_eq!(similarity("dance", "dance"), 3);
    assert!(similarity("tonight", "tonite") < 0);
}
