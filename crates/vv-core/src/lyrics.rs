//! Song lyrics as timed caption words: from an `.lrc` file (line or word
//! times), aligned onto the transcription of the song, or laid on the beat
//! markers. The subtitle templates then style them like any subtitle.

use crate::CaptionWord;

/// A timed line of an `.lrc`; `words` only for enhanced (`<mm:ss.xx>`) files.
#[derive(Debug, Clone, PartialEq)]
pub struct LyricLine {
    pub start_ms: u32,
    pub text: String,
    pub words: Vec<(u32, String)>,
}

/// Longest a line lasts when nothing follows it.
const LAST_LINE_MS: u32 = 4000;
const MAX_LINE_MS: u32 = 8000;

/// `[mm:ss]`, `[mm:ss.xx]`, `[mm:ss.xxx]` or `[mm:ss:xx]` in ms.
fn parse_time(tag: &str) -> Option<u32> {
    let (minutes, rest) = tag.split_once(':')?;
    let minutes: u32 = minutes.trim().parse().ok()?;
    let (seconds, fraction) = match rest.split_once(['.', ':']) {
        Some((s, f)) => (s, f),
        None => (rest, ""),
    };
    let seconds: u32 = seconds.trim().parse().ok()?;
    if seconds >= 60 {
        return None;
    }
    let fraction = fraction.trim();
    let ms = match fraction.len() {
        0 => 0,
        1 => fraction.parse::<u32>().ok()? * 100,
        2 => fraction.parse::<u32>().ok()? * 10,
        _ => fraction.get(..3)?.parse::<u32>().ok()?,
    };
    Some(minutes * 60_000 + seconds * 1000 + ms)
}

/// The timed lines of an `.lrc`, sorted, with `[offset:]` applied. Empty
/// lines are kept: they end the line before (an instrumental break).
pub fn parse_lrc(text: &str) -> Vec<LyricLine> {
    let mut offset: i64 = 0;
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(tag) = rest.strip_prefix('[') {
            let Some(end) = tag.find(']') else {
                break;
            };
            let inside = &tag[..end];
            if let Some(value) = inside.strip_prefix("offset:") {
                offset = value.trim().parse().unwrap_or(0);
            } else if let Some(ms) = parse_time(inside) {
                times.push(ms);
            }
            rest = tag[end + 1..].trim_start();
        }
        if times.is_empty() {
            continue;
        }
        let (text, words) = enhanced_words(rest, times[0]);
        for ms in times {
            lines.push(LyricLine {
                start_ms: ms,
                text: text.clone(),
                words: words.clone(),
            });
        }
    }
    // A positive offset shows the lyrics earlier.
    for line in &mut lines {
        line.start_ms = (line.start_ms as i64 - offset).max(0) as u32;
        for word in &mut line.words {
            word.0 = (word.0 as i64 - offset).max(0) as u32;
        }
    }
    lines.sort_by_key(|l| l.start_ms);
    lines
}

/// The plain text of a line and, if it carries `<mm:ss.xx>` tags, its words
/// with their start times (untagged leading words start with the line).
fn enhanced_words(line: &str, line_start: u32) -> (String, Vec<(u32, String)>) {
    if !line.contains('<') {
        return (collapse(line), Vec::new());
    }
    let mut words = Vec::new();
    let mut plain = String::new();
    let mut rest = line;
    let mut current = line_start;
    loop {
        let (before, after) = match rest.find('<') {
            Some(at) => (&rest[..at], Some(&rest[at + 1..])),
            None => (rest, None),
        };
        plain.push_str(before);
        // Several words after one tag share its time.
        words.extend(before.split_whitespace().map(|w| (current, w.to_owned())));
        let Some(after) = after else {
            break;
        };
        let Some(end) = after.find('>') else {
            plain.push_str(after);
            break;
        };
        current = parse_time(&after[..end]).unwrap_or(current);
        rest = &after[end + 1..];
    }
    (collapse(&plain), words)
}

fn collapse(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Caption words of `lines`: a line lasts until the next one (at most
/// `MAX_LINE_MS`); without word times its words share it by length.
pub fn lines_to_words(lines: &[LyricLine]) -> Vec<CaptionWord> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        if line.text.is_empty() {
            continue;
        }
        let next = lines.get(i + 1).map(|l| l.start_ms);
        let end = next
            .unwrap_or(line.start_ms + LAST_LINE_MS)
            .min(line.start_ms + MAX_LINE_MS)
            .max(line.start_ms + 1);
        if line.words.is_empty() {
            let words: Vec<&str> = line.text.split_whitespace().collect();
            out.extend(spread(&words, line.start_ms, end));
        } else {
            for (k, (start, text)) in line.words.iter().enumerate() {
                let word_end = line.words.get(k + 1).map_or(end, |w| w.0).max(*start + 1);
                out.push(CaptionWord {
                    text: text.clone(),
                    start_ms: *start,
                    end_ms: word_end,
                });
            }
        }
    }
    out
}

/// `words` laid across `start..end`, each taking time by its length.
fn spread(words: &[&str], start: u32, end: u32) -> Vec<CaptionWord> {
    let weights: Vec<u32> = words.iter().map(|w| w.chars().count() as u32 + 2).collect();
    let total: u32 = weights.iter().sum::<u32>().max(1);
    let span = end.saturating_sub(start).max(words.len() as u32);
    let mut at = start;
    let mut used = 0;
    words
        .iter()
        .zip(&weights)
        .map(|(word, weight)| {
            used += weight;
            let to = (start as u64 + span as u64 * used as u64 / total as u64) as u32;
            let word = CaptionWord {
                text: (*word).to_owned(),
                start_ms: at,
                end_ms: to.max(at + 1),
            };
            at = word.end_ms;
            word
        })
        .collect()
}

/// Plain lyrics laid on the beats: each line starts on a beat, `per_line`
/// beats after the one before, and its words share the time until the next.
pub fn on_beats(lyrics: &str, beats_ms: &[u32], per_line: usize) -> Vec<CaptionWord> {
    let lines: Vec<&str> = lyrics
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let step = per_line.max(1);
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let Some(&start) = beats_ms.get(i * step) else {
            break;
        };
        let end = beats_ms
            .get((i + 1) * step)
            .copied()
            .unwrap_or(start + LAST_LINE_MS);
        let words: Vec<&str> = line.split_whitespace().collect();
        out.extend(spread(&words, start, end));
    }
    out
}

/// Lowercase letters and digits only, for comparing sung and written words.
fn normalize(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ä' | 'ã' => 'a',
            'è' | 'é' | 'ê' | 'ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' => 'i',
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' => 'o',
            'ù' | 'ú' | 'û' | 'ü' => 'u',
            other => other,
        })
        .collect()
}

fn similarity(a: &str, b: &str) -> i32 {
    if a.is_empty() || b.is_empty() {
        return -1;
    }
    if a == b {
        return 3;
    }
    let distance = edit_distance(a, b);
    let longest = a.chars().count().max(b.chars().count());
    if longest >= 4 && distance * 3 <= longest {
        1
    } else {
        -1
    }
}

fn edit_distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let above = row[j + 1];
            row[j + 1] = (above + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != *cb));
            diagonal = above;
        }
    }
    row[b.len()]
}

/// The words of `lyrics` timed by the transcription of the song: sung words
/// matched to written ones (global alignment), the unmatched written ones
/// placed evenly between their matched neighbours.
pub fn align(lyrics: &str, transcript: &[CaptionWord]) -> Vec<CaptionWord> {
    let written: Vec<&str> = lyrics.split_whitespace().collect();
    if written.is_empty() {
        return Vec::new();
    }
    if transcript.is_empty() {
        return Vec::new();
    }
    let a: Vec<String> = written.iter().map(|w| normalize(w)).collect();
    let b: Vec<String> = transcript.iter().map(|w| normalize(&w.text)).collect();
    const GAP: i32 = -1;
    let (n, m) = (a.len(), b.len());
    let mut score = vec![vec![0i32; m + 1]; n + 1];
    for (i, row) in score.iter_mut().enumerate() {
        row[0] = i as i32 * GAP;
    }
    for (j, cell) in score[0].iter_mut().enumerate() {
        *cell = j as i32 * GAP;
    }
    for i in 1..=n {
        for j in 1..=m {
            let diagonal = score[i - 1][j - 1] + similarity(&a[i - 1], &b[j - 1]);
            score[i][j] = diagonal
                .max(score[i - 1][j] + GAP)
                .max(score[i][j - 1] + GAP);
        }
    }
    let mut matched: Vec<Option<usize>> = vec![None; n];
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 {
        let s = similarity(&a[i - 1], &b[j - 1]);
        if score[i][j] == score[i - 1][j - 1] + s && s > 0 {
            matched[i - 1] = Some(j - 1);
            i -= 1;
            j -= 1;
        } else if score[i][j] == score[i - 1][j] + GAP {
            i -= 1;
        } else if score[i][j] == score[i][j - 1] + GAP {
            j -= 1;
        } else {
            i -= 1;
            j -= 1;
        }
    }
    let mut out: Vec<CaptionWord> = written
        .iter()
        .zip(&matched)
        .map(|(text, m)| CaptionWord {
            text: (*text).to_owned(),
            start_ms: m.map_or(0, |j| transcript[j].start_ms),
            end_ms: m.map_or(0, |j| transcript[j].end_ms),
        })
        .collect();
    fill_unmatched(&mut out, &matched, transcript);
    out
}

/// Times for the written words no sung word matched: evenly between the
/// matched words around them; at either end over the sung words left there,
/// or at the transcription's average pace.
fn fill_unmatched(out: &mut [CaptionWord], matched: &[Option<usize>], transcript: &[CaptionWord]) {
    let pace = {
        let total: u32 = transcript
            .iter()
            .map(|w| w.end_ms.saturating_sub(w.start_ms))
            .sum();
        (total / transcript.len().max(1) as u32).clamp(150, 600)
    };
    let mut k = 0;
    while k < out.len() {
        if matched[k].is_some() {
            k += 1;
            continue;
        }
        let run_start = k;
        while k < out.len() && matched[k].is_none() {
            k += 1;
        }
        let count = (k - run_start) as u32;
        let before = run_start.checked_sub(1).map(|p| out[p].end_ms);
        let after = (k < out.len()).then(|| out[k].start_ms);
        // Sung words left over at either end bound the run, if long enough.
        let head = transcript[0].start_ms;
        let tail = transcript[transcript.len() - 1].end_ms;
        let (from, to) = match (before, after) {
            (Some(from), Some(to)) => (from, to.max(from + count)),
            (Some(from), None) if tail >= from + 100 * count => (from, tail),
            (Some(from), None) => (from, from + pace * count),
            (None, Some(to)) if to >= head + 100 * count => (head, to),
            (None, Some(to)) => (to.saturating_sub(pace * count), to),
            (None, None) => (head, head + pace * count),
        };
        let step = (to - from) / count.max(1);
        for (n, word) in out[run_start..k].iter_mut().enumerate() {
            word.start_ms = from + step * n as u32;
            word.end_ms = (word.start_ms + step).max(word.start_ms + 1);
        }
    }
}

#[cfg(test)]
#[path = "tests/lyrics.rs"]
mod tests;
