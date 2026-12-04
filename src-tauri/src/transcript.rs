use serde::{Deserialize, Serialize};
use std::path::Path;

/// A single study phrase: a short run of words with start/end times (seconds)
/// so the UI can advance by WPM or play just that slice of audio.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Phrase {
    pub index: usize,
    pub start: f64,
    pub end: f64,
    pub text: String,
}

const GAP_BREAK_MS: i64 = 800; // a pause longer than this forces a phrase break

/// Parse a transcript file (json3 preferred, vtt fallback) into phrases.
pub fn parse_file(path: &Path, max_words: usize) -> Result<Vec<Phrase>, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case("json3") || raw.trim_start().starts_with('{') {
        return parse_json3_phrases(&raw, max_words);
    }
    Ok(chunk_into_phrases(parse_vtt(&raw), max_words.max(3)))
}

pub(crate) fn parse_json3_phrases(raw: &str, max_words: usize) -> Result<Vec<Phrase>, String> {
    let words = parse_json3(raw)?;
    Ok(chunk_into_phrases(words, max_words.max(3)))
}

#[derive(Deserialize)]
struct J3Root {
    events: Option<Vec<J3Event>>,
}
#[derive(Deserialize)]
struct J3Event {
    #[serde(rename = "tStartMs")]
    t_start_ms: Option<i64>,
    segs: Option<Vec<J3Seg>>,
}
#[derive(Deserialize)]
struct J3Seg {
    utf8: Option<String>,
    #[serde(rename = "tOffsetMs")]
    t_offset_ms: Option<i64>,
}

/// Reconstruct a monotonic (time, word) stream from json3, dropping the
/// roll-up repeats that auto-captions emit (their timestamps go backwards).
fn parse_json3(raw: &str) -> Result<Vec<(i64, String)>, String> {
    let root: J3Root = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let mut words: Vec<(i64, String)> = Vec::new();
    let mut last_t = -1i64;
    for ev in root.events.unwrap_or_default() {
        let base = ev.t_start_ms.unwrap_or(0);
        let Some(segs) = ev.segs else { continue };
        for seg in segs {
            let Some(text) = seg.utf8 else { continue };
            let token = text.trim();
            if token.is_empty() {
                continue;
            }
            let t = base + seg.t_offset_ms.unwrap_or(0);
            if t <= last_t {
                continue; // roll-up duplicate
            }
            last_t = t;
            words.push((t, token.to_string()));
        }
    }
    Ok(words)
}

/// Minimal VTT fallback: strip inline timing tags, dedupe identical lines, and
/// emit one (time, word-run) per cue. Used only when json3 is unavailable.
fn parse_vtt(raw: &str) -> Vec<(i64, String)> {
    let mut words: Vec<(i64, String)> = Vec::new();
    let mut last_line = String::new();
    let mut last_t = -1i64;
    let mut cue_start: Option<i64> = None;

    for line in raw.lines() {
        let line = line.trim();
        if let Some((a, _b)) = line.split_once("-->") {
            cue_start = parse_vtt_ts(a.trim());
            continue;
        }
        if line.is_empty()
            || line == "WEBVTT"
            || line.starts_with("Kind:")
            || line.starts_with("Language:")
            || line.starts_with("NOTE")
        {
            continue;
        }
        let Some(start) = cue_start else { continue };
        let cleaned = strip_tags(line);
        let cleaned = cleaned.trim();
        if cleaned.is_empty() || cleaned == last_line {
            continue;
        }
        last_line = cleaned.to_string();
        // Spread the cue's words evenly across a nominal 2.5s window.
        let toks: Vec<&str> = cleaned.split_whitespace().collect();
        let span = 2500i64;
        for (i, tok) in toks.iter().enumerate() {
            let t = start + (i as i64) * (span / toks.len().max(1) as i64);
            if t <= last_t {
                continue;
            }
            last_t = t;
            words.push((t, tok.to_string()));
        }
    }
    words
}

fn strip_tags(s: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in s.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&#39;", "'")
}

fn parse_vtt_ts(s: &str) -> Option<i64> {
    // HH:MM:SS.mmm or MM:SS.mmm
    let parts: Vec<&str> = s.split(':').collect();
    let (h, m, sec) = match parts.as_slice() {
        [h, m, s] => (h.parse::<i64>().ok()?, m.parse::<i64>().ok()?, *s),
        [m, s] => (0, m.parse::<i64>().ok()?, *s),
        _ => return None,
    };
    let (s_whole, ms) = match sec.split_once('.') {
        Some((a, b)) => (a.parse::<i64>().ok()?, format!("{:0<3}", b)[..3].parse::<i64>().ok()?),
        None => (sec.parse::<i64>().ok()?, 0),
    };
    Some(((h * 3600 + m * 60 + s_whole) * 1000) + ms)
}

/// Group the word stream into phrases of up to `max_words`, breaking early on
/// long pauses so phrases roughly track sentence boundaries.
fn chunk_into_phrases(words: Vec<(i64, String)>, max_words: usize) -> Vec<Phrase> {
    let mut phrases: Vec<Phrase> = Vec::new();
    if words.is_empty() {
        return phrases;
    }
    let mut cur: Vec<String> = Vec::new();
    let mut cur_start = words[0].0;

    for i in 0..words.len() {
        let (t, ref w) = words[i];
        if cur.is_empty() {
            cur_start = t;
        }
        cur.push(w.clone());

        let next_gap = words.get(i + 1).map(|(nt, _)| nt - t).unwrap_or(i64::MAX);
        let is_last = i + 1 == words.len();
        let break_here = is_last || cur.len() >= max_words || next_gap > GAP_BREAK_MS;

        if break_here {
            phrases.push(Phrase {
                index: phrases.len(),
                start: cur_start as f64 / 1000.0,
                end: t as f64 / 1000.0, // refined below
                text: cur.join(" "),
            });
            cur.clear();
        }
    }

    // Set each phrase's end to the next phrase's start so audio playback of a
    // phrase covers the gap up to the following one.
    for i in 0..phrases.len() {
        let end = if i + 1 < phrases.len() {
            phrases[i + 1].start
        } else {
            phrases[i].end + 2.0
        };
        phrases[i].end = end.max(phrases[i].start + 0.4);
    }
    phrases
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_captions_keep_their_timing_and_accented_text() {
        let phrases = parse_json3_phrases(include_str!("../examples/sample-caption.json"), 10)
            .expect("bundled sample should parse");
        assert_eq!(phrases.len(), 3);
        assert_eq!(phrases[0].start, 0.0);
        assert_eq!(phrases[0].end, 2.8);
        assert_eq!(phrases[0].text, "Después de la lluvia, salí a caminar.");
        assert!(phrases[2].text.contains("pájaros"));
    }

    #[test]
    fn malformed_caption_json_returns_an_error() {
        assert!(parse_json3_phrases("not json", 10).is_err());
    }
}
