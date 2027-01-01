//! Song lyrics: what to look for, how to read what comes back, and where
//! to keep it.
//!
//! Lyrics come from [LRCLIB](https://lrclib.net), an open collection of
//! lyrics, most of them timed line by line in the LRC format. This module
//! has no network code: the app sends the request this module describes
//! ([`Query`]), and hands the answers to [`pick`] and [`Record::lyrics`].
//! Answers are kept on disk by [`LyricsCache`], so a song is looked up once.

use std::fs;
use std::io;
use std::ops::RangeInclusive;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::media::Track;

/// How far a song's length may be from the one playing, in milliseconds,
/// for it to count as the same recording. LRCLIB uses two seconds too.
pub const DURATION_TOLERANCE_MS: u64 = 2_000;

/// How long a song without lyrics is remembered before asking again, in
/// seconds. Someone may have added them since.
pub const MISS_TTL_SECS: u64 = 7 * 24 * 60 * 60;

/// Longest lyrics, in bytes, before and after repeated lines are written
/// out. Anyone can add lyrics to LRCLIB, and the longest real ones are far
/// shorter.
const MAX_LYRICS_BYTES: usize = 256 * 1024;

/// Most lines timed lyrics may have, with repeated ones written out.
const MAX_LINES: usize = 10_000;

/// One timed line. An empty `text` is a gap, such as a solo, where the
/// line before should no longer show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    /// When the line starts, in milliseconds from the start of the song.
    pub at_ms: u64,
    pub text: String,
}

/// The lyrics of a song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Lyrics {
    /// Lines with the time each starts, in order.
    Synced { lines: Vec<Line> },
    /// The words without times.
    Plain { text: String },
    /// The song has no words.
    Instrumental,
}

/// Reads LRC text into lines in time order.
///
/// Lines without a time tag, such as `[ar:Artist]`, are left out. A line
/// with several time tags is sung several times and appears at each. Word
/// times (`<00:12.30>`) from enhanced LRC are dropped, and `[offset:...]`
/// is applied. Text too long for the lyrics of a song gives no lines.
#[must_use]
pub fn parse_lrc(text: &str) -> Vec<Line> {
    if text.len() > MAX_LYRICS_BYTES {
        return Vec::new();
    }
    let mut bytes = 0;
    let mut offset_ms: i64 = 0;
    let mut lines = Vec::new();
    for raw in text.lines() {
        let mut rest = raw.trim();
        let mut times = Vec::new();
        while let Some(tag) = rest.strip_prefix('[') {
            let Some(end) = tag.find(']') else { break };
            let inside = &tag[..end];
            if let Some(ms) = parse_time(inside) {
                times.push(ms);
            } else if let Some(value) = inside.strip_prefix("offset:") {
                if let Ok(value) = value.trim().parse() {
                    offset_ms = value;
                }
            } else if !times.is_empty() {
                // Once timed, a label such as [Intro] is part of the text.
                break;
            }
            rest = tag[end + 1..].trim_start();
        }
        if times.is_empty() {
            continue;
        }
        let words = strip_word_times(rest);
        // A few times in front of a long line already add up to a lot.
        bytes += words.len().saturating_mul(times.len());
        if bytes > MAX_LYRICS_BYTES || lines.len() + times.len() > MAX_LINES {
            return Vec::new();
        }
        for at in times {
            lines.push(Line {
                at_ms: at,
                text: words.clone(),
            });
        }
    }
    // The last valid offset applies to the entire file, even in a footer.
    for line in &mut lines {
        line.at_ms = if offset_ms >= 0 {
            line.at_ms.saturating_sub(offset_ms.unsigned_abs())
        } else {
            line.at_ms.saturating_add(offset_ms.unsigned_abs())
        };
    }
    // Stable, so lines at the same time keep their order.
    lines.sort_by_key(|line| line.at_ms);
    lines
}

/// `mm:ss`, `mm:ss.x`, `mm:ss.xx` or `mm:ss.xxx` in milliseconds.
fn parse_time(tag: &str) -> Option<u64> {
    let (minutes, seconds) = tag.split_once(':')?;
    let minutes: u64 = digits(minutes)?;
    let (whole, fraction) = seconds.split_once(['.', ':']).unwrap_or((seconds, ""));
    let whole: u64 = digits(whole)?;
    if whole >= 60 {
        return None;
    }
    let fraction_ms = match fraction.len() {
        0 => 0,
        1 => digits(fraction)? * 100,
        2 => digits(fraction)? * 10,
        3 => digits(fraction)?,
        _ => return None,
    };
    minutes
        .checked_mul(60)?
        .checked_add(whole)?
        .checked_mul(1_000)?
        .checked_add(fraction_ms)
}

fn digits(text: &str) -> Option<u64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

/// `text` without `<mm:ss.xx>` word times, with spaces tidied.
fn strip_word_times(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        let after = &rest[start + 1..];
        // A time holds no other `<`, so there is no need to look past one.
        match after.find(['<', '>']) {
            Some(end) if after[end..].starts_with('>') && parse_time(&after[..end]).is_some() => {
                out.push_str(&rest[..start]);
                rest = &after[end + 1..];
            }
            _ => {
                out.push_str(&rest[..=start]);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The song lengths LRCLIB's `/api/get` takes, in seconds. It answers
/// others with an error rather than "not found".
const GET_SECONDS: RangeInclusive<u64> = 1..=3_600;

/// What to look for: the song playing, tidied up for the search.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub title: String,
    pub artist: String,
    pub album: String,
    /// How long the song is, if the player says.
    pub duration_ms: Option<u64>,
}

impl Query {
    /// The query for `track`, or `None` if it has no title.
    ///
    /// Video sites name songs like videos, so words such as "(Official
    /// Video)" are dropped from the title, an artist written in front of
    /// the title is taken from there, and " - Topic" is dropped from
    /// YouTube's channels for artists.
    #[must_use]
    pub fn new(track: &Track, duration_ms: Option<u64>) -> Option<Self> {
        let mut artist = track.artist.trim();
        artist = artist.strip_suffix(" - Topic").unwrap_or(artist).trim();
        let mut title = clean_title(&track.title);

        if artist.is_empty() {
            if let Some((front, back)) = title.split_once(" - ") {
                let (front, back) = (front.trim().to_owned(), back.trim().to_owned());
                return Self::from_parts(back, front, track, duration_ms);
            }
        } else if let Some(back) = strip_prefix_ignore_case(&title, artist).and_then(after_dash) {
            title = back.trim().to_owned();
        }
        Self::from_parts(title, artist.to_owned(), track, duration_ms)
    }

    fn from_parts(
        title: String,
        artist: String,
        track: &Track,
        duration_ms: Option<u64>,
    ) -> Option<Self> {
        if title.is_empty() {
            return None;
        }
        Some(Self {
            title,
            artist,
            album: track.album.trim().to_owned(),
            duration_ms,
        })
    }

    /// The parameters of LRCLIB's `/api/get`, which finds one song by its
    /// exact names and length.
    ///
    /// `None` without a length or an artist, which it needs, for a length
    /// it turns down, such as a mix of over an hour, and for names in other
    /// scripts than Latin, which it does not find: Cyrillic ones, for one.
    /// [`Self::search_params`] is the way then.
    #[must_use]
    pub fn get_params(&self) -> Option<Vec<(&'static str, String)>> {
        // In whole seconds, rounded.
        let duration = (self.duration_ms? + 500) / 1_000;
        if !GET_SECONDS.contains(&duration) {
            return None;
        }
        let latin = |text: &str| {
            text.chars()
                .filter(|c| c.is_alphabetic())
                .all(|c| c.is_ascii_alphabetic() || ('\u{c0}'..='\u{24f}').contains(&c))
        };
        if self.artist.is_empty() || !latin(&self.title) || !latin(&self.artist) {
            return None;
        }
        Some(vec![
            ("track_name", self.title.clone()),
            ("artist_name", self.artist.clone()),
            ("album_name", self.album.clone()),
            ("duration", duration.to_string()),
        ])
    }

    /// The parameters of LRCLIB's `/api/search`, which finds up to 20
    /// songs by any of their words. It only matches Latin words, so a
    /// Cyrillic song is found through its artist's Latin name, if any.
    #[must_use]
    pub fn search_params(&self) -> Vec<(&'static str, String)> {
        let words = format!("{} {}", self.artist, self.title);
        vec![("q", words.trim().to_owned())]
    }

    /// A name for this song's file in the cache: the same song always gets
    /// the same name, and it is safe as a file name.
    #[must_use]
    pub fn cache_key(&self) -> String {
        let seconds = self.duration_ms.map_or(0, |ms| (ms + 500) / 1_000);
        let key = format!(
            "{}\u{0}{}\u{0}{}\u{0}{seconds}",
            normalize(&self.artist),
            normalize(&self.title),
            normalize(&self.album)
        );
        format!("{:016x}", fnv1a(key.as_bytes()))
    }
}

/// Words in brackets that a video adds to a song's name.
const VIDEO_WORDS: &[&str] = &[
    "official",
    "video",
    "audio",
    "lyric",
    "lyrics",
    "visualizer",
    "visualiser",
    "mv",
    "m/v",
    "hd",
    "hq",
    "4k",
    "clip",
    "explicit",
];

/// `title` without bracketed parts like "(Official Video)" or "[HD]".
fn clean_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut rest = title;
    while let Some(start) = rest.find(['(', '[']) {
        let close = if rest[start..].starts_with('(') {
            ')'
        } else {
            ']'
        };
        let Some(len) = rest[start + 1..].find(close) else {
            break;
        };
        let inside = &rest[start + 1..start + 1 + len];
        let is_video = inside
            .to_lowercase()
            .split(|c: char| !(c.is_alphanumeric() || c == '/'))
            .any(|word| VIDEO_WORDS.contains(&word));
        out.push_str(&rest[..start]);
        if !is_video {
            out.push_str(&rest[start..=start + 1 + len]);
        }
        rest = &rest[start + 2 + len..];
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn strip_prefix_ignore_case<'a>(text: &'a str, prefix: &str) -> Option<&'a str> {
    let head = text.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &text[prefix.len()..])
        .or_else(|| (head.to_lowercase() == prefix.to_lowercase()).then(|| &text[prefix.len()..]))
}

/// What follows the dash that `text` starts with, if it has a space on
/// either side. One without is a hyphen inside a word, as in "X-Ray".
fn after_dash(text: &str) -> Option<&str> {
    let back = text.trim_start().strip_prefix('-')?;
    (text.starts_with(' ') || back.starts_with(' ')).then_some(back)
}

/// A title without anything in brackets, normalized. One that is all in
/// brackets, such as "(Intro)", is taken whole.
fn bare_title(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut depth = 0_u32;
    for c in title.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    if out.trim().is_empty() {
        return normalize(title);
    }
    normalize(&out)
}

/// The artists credited, each normalized: "A & B feat. C" is three, so
/// "A and B" and "A, B" match each other but "Other A" matches neither.
///
/// A word joins two names only between them, so the artists "X" and
/// "Lil Nas X" keep theirs. "x" comes last, since the others can follow a
/// name that ends in it.
fn artist_names(artist: &str) -> Vec<String> {
    artist
        .to_lowercase()
        .split([',', '&', ';', '/', '+'])
        .flat_map(|part| {
            let mut part = part.trim().to_owned();
            for joiner in [
                " feat. ", " feat ", " ft. ", " ft ", " and ", " with ", " x ",
            ] {
                part = part.replace(joiner, ",");
            }
            part.split(',').map(normalize).collect::<Vec<_>>()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

/// Lowercase letters and digits, single spaces between words: names that
/// differ only in case or punctuation compare equal. A name of nothing but
/// punctuation, such as "!!!", stays as it is.
fn normalize(text: &str) -> String {
    let words = text
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    if words.is_empty() {
        text.trim().to_owned()
    } else {
        words
    }
}

/// FNV-1a, 64 bits: small and the same in every build, unlike the
/// standard library's hasher, so cache names stay valid across versions.
fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// A song as LRCLIB describes it.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    pub track_name: String,
    pub artist_name: String,
    #[serde(default)]
    pub album_name: Option<String>,
    /// In seconds.
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub instrumental: bool,
    #[serde(default)]
    pub plain_lyrics: Option<String>,
    #[serde(default)]
    pub synced_lyrics: Option<String>,
}

impl Record {
    /// Its lyrics: timed if it has timed lines, else plain, else none.
    #[must_use]
    pub fn lyrics(&self) -> Option<Lyrics> {
        if let Some(synced) = &self.synced_lyrics {
            let lines = parse_lrc(synced);
            if lines.iter().any(|line| !line.text.is_empty()) {
                return Some(Lyrics::Synced { lines });
            }
        }
        if let Some(plain) = &self.plain_lyrics
            && !plain.trim().is_empty()
            && plain.len() <= MAX_LYRICS_BYTES
        {
            return Some(Lyrics::Plain {
                text: plain.trim().to_owned(),
            });
        }
        self.instrumental.then_some(Lyrics::Instrumental)
    }

    fn duration_ms(&self) -> Option<u64> {
        let seconds = self.duration.filter(|d| d.is_finite() && *d >= 0.0)?;
        // Song lengths are far below where this cast loses anything.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some((seconds * 1_000.0).round() as u64)
    }
}

/// The record that best fits `query`, or `None` if none has lyrics for
/// the same song.
///
/// A search also finds other songs by the same artist, so the title must
/// match, leaving out bracketed parts such as "(feat. Someone)", and so
/// must one of the artists, if the player names any. A record whose length
/// is more than [`DURATION_TOLERANCE_MS`] off is another recording, such as
/// a live or radio version, whose lines would fall at the wrong times.
/// Among the rest, timed lyrics beat plain ones, then the exact title, and
/// the closest length.
#[must_use]
pub fn pick<'a>(records: &'a [Record], query: &Query) -> Option<&'a Record> {
    let title = normalize(&query.title);
    let bare = bare_title(&query.title);
    let artists = artist_names(&query.artist);
    records
        .iter()
        .filter_map(|record| {
            let lyrics = record.lyrics()?;
            let off = match (query.duration_ms, record.duration_ms()) {
                (Some(want), Some(have)) => want.abs_diff(have),
                _ => 0,
            };
            if off > DURATION_TOLERANCE_MS {
                return None;
            }
            let exact_title = normalize(&record.track_name) == title;
            if !exact_title && bare_title(&record.track_name) != bare {
                return None;
            }
            let same_artist = artist_names(&record.artist_name)
                .iter()
                .any(|name| artists.contains(name));
            if !artists.is_empty() && !same_artist {
                return None;
            }
            let synced = matches!(lyrics, Lyrics::Synced { .. });
            Some(((synced, exact_title, u64::MAX - off), record))
        })
        .max_by_key(|(score, _)| *score)
        .map(|(_, record)| record)
}

/// What the cache knows about a song.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheEntry {
    /// `None` if LRCLIB had no lyrics for it.
    pub lyrics: Option<Lyrics>,
    /// When it was looked up, in Unix seconds.
    pub fetched_at: u64,
}

impl CacheEntry {
    /// Whether it still holds at `now` (Unix seconds). Lyrics found always
    /// do; a song without them is asked about again after
    /// [`MISS_TTL_SECS`].
    #[must_use]
    pub fn is_fresh(&self, now: u64) -> bool {
        self.lyrics.is_some() || now.saturating_sub(self.fetched_at) < MISS_TTL_SECS
    }
}

/// Lyrics kept on disk, one small JSON file per song.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsCache {
    dir: PathBuf,
}

impl LyricsCache {
    #[must_use]
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn path(&self, query: &Query) -> PathBuf {
        self.dir.join(format!("{}.json", query.cache_key()))
    }

    /// What is known about `query`'s song at `now` (Unix seconds), or
    /// `None` if it has to be looked up. A file that cannot be read counts
    /// as not looked up.
    #[must_use]
    pub fn get(&self, query: &Query, now: u64) -> Option<CacheEntry> {
        let text = fs::read_to_string(self.path(query)).ok()?;
        let entry: CacheEntry = serde_json::from_str(crate::file::strip_bom(&text)).ok()?;
        entry.is_fresh(now).then_some(entry)
    }

    /// Remembers `entry` for `query`'s song.
    ///
    /// # Errors
    ///
    /// Returns an error if the file cannot be written.
    pub fn put(&self, query: &Query, entry: &CacheEntry) -> io::Result<()> {
        let text = serde_json::to_string(entry).map_err(io::Error::other)?;
        crate::file::write_atomic(&self.path(query), &text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(at_ms: u64, text: &str) -> Line {
        Line {
            at_ms,
            text: text.to_owned(),
        }
    }

    fn track(title: &str, artist: &str) -> Track {
        Track {
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: "Album".to_owned(),
        }
    }

    fn query(title: &str, artist: &str, duration_ms: Option<u64>) -> Query {
        Query::new(&track(title, artist), duration_ms).expect("query")
    }

    fn record(title: &str, artist: &str, seconds: f64, synced: bool) -> Record {
        Record {
            track_name: title.to_owned(),
            artist_name: artist.to_owned(),
            album_name: None,
            duration: Some(seconds),
            instrumental: false,
            plain_lyrics: Some("first line\nsecond line".to_owned()),
            synced_lyrics: synced
                .then(|| "[00:01.00] first line\n[00:03.00] second line".to_owned()),
        }
    }

    #[test]
    fn parses_timed_lines() {
        let lines =
            parse_lrc("[ar:Someone]\n[00:12.34] One\n[01:02.5]Two\n[00:05]Zero\n\nnot timed");
        assert_eq!(
            lines,
            vec![
                line(5_000, "Zero"),
                line(12_340, "One"),
                line(62_500, "Two")
            ]
        );
    }

    #[test]
    fn parses_three_digit_fractions_and_gaps() {
        let lines = parse_lrc("[00:01.234]Hey\n[00:04.000]");
        assert_eq!(lines, vec![line(1_234, "Hey"), line(4_000, "")]);
    }

    #[test]
    fn repeats_a_line_with_several_times() {
        let lines = parse_lrc("[00:10.00][00:30.00]Chorus\n[00:20.00]Verse");
        assert_eq!(
            lines,
            vec![
                line(10_000, "Chorus"),
                line(20_000, "Verse"),
                line(30_000, "Chorus")
            ]
        );
    }

    #[test]
    fn drops_word_times_and_applies_the_offset() {
        let lines = parse_lrc("[offset:+500]\n[00:10.00]<00:10.00> Hello <00:10.50> world");
        assert_eq!(lines, vec![line(9_500, "Hello world")]);
    }

    #[test]
    fn leaves_out_text_too_long_for_a_song() {
        // Every time repeats the text, so a small file could fill memory.
        let words = "la ".repeat(40_000);
        let repeated = format!("{}{words}", "[00:01]".repeat(10));
        assert!(parse_lrc(&repeated).is_empty());
        assert!(parse_lrc(&"[00:01]".repeat(MAX_LINES + 1)).is_empty());
        assert_eq!(parse_lrc(&"[00:01]".repeat(MAX_LINES)).len(), MAX_LINES);

        let long = Some("a".repeat(MAX_LYRICS_BYTES + 1));
        let mut song = record("A", "B", 1.0, false);
        song.plain_lyrics.clone_from(&long);
        song.synced_lyrics = long.map(|text| format!("[00:01]{text}"));
        assert_eq!(song.lyrics(), None);
    }

    #[test]
    fn keeps_other_marks_around_word_times() {
        let lines = parse_lrc("[00:01]I <3 <00:01.00>you <and> << <00:02>me");
        assert_eq!(lines, vec![line(1_000, "I <3 you <and> << me")]);
    }

    #[test]
    fn keeps_bracketed_text_after_multiple_timestamps() {
        assert_eq!(
            parse_lrc("[00:01][00:02][Intro] [Part 1]"),
            vec![
                line(1000, "[Intro] [Part 1]"),
                line(2000, "[Intro] [Part 1]")
            ]
        );
    }

    #[test]
    fn offsets_in_a_footer_shift_the_whole_file() {
        let body = "[00:00.25]A\n[00:02]B";
        assert_eq!(
            parse_lrc(&format!("{body}\n[offset:500]")),
            vec![line(0, "A"), line(1500, "B")]
        );
        assert_eq!(
            parse_lrc(&format!("{body}\n[offset:-500]")),
            parse_lrc(&format!("[offset:-500]\n{body}"))
        );
    }

    #[test]
    fn ignores_tags_that_are_not_times() {
        assert_eq!(
            parse_lrc("[00:61.00]Bad\n[ab:cd]Bad\n[00:01.0000]Bad"),
            Vec::new()
        );
    }

    #[test]
    fn keeps_angle_brackets_that_are_not_times() {
        assert_eq!(parse_lrc("[00:01.00]<3 you"), vec![line(1_000, "<3 you")]);
    }

    #[test]
    fn cleans_video_titles() {
        assert_eq!(query("Song (Official Video)", "Band", None).title, "Song");
        assert_eq!(
            query("Song [Official Music Video] [4K]", "Band", None).title,
            "Song"
        );
        assert_eq!(query("Song (Lyrics)", "Band", None).title, "Song");
        // Brackets that are part of the song's name stay.
        assert_eq!(
            query("Song (feat. Other)", "Band", None).title,
            "Song (feat. Other)"
        );
        assert_eq!(
            query("Song (Remastered 2011)", "Band", None).title,
            "Song (Remastered 2011)"
        );
    }

    #[test]
    fn takes_the_artist_from_the_title() {
        let q = query("Band - Song (Official Video)", "Band - Topic", None);
        assert_eq!((q.title.as_str(), q.artist.as_str()), ("Song", "Band"));
        let q = query("Band - Song", "", None);
        assert_eq!((q.title.as_str(), q.artist.as_str()), ("Song", "Band"));
        let q = query("МАЙОТ - Пісня", "майот", None);
        assert_eq!(q.title, "Пісня");
        assert_eq!(query("Band- Song", "Band", None).title, "Song");
        assert_eq!(query("Band -Song", "Band", None).title, "Song");
    }

    #[test]
    fn keeps_a_hyphenated_title_that_starts_like_the_artist() {
        let q = query("X-Ray", "X", Some(200_000));
        assert_eq!(q.title, "X-Ray");
        let records = [record("X-Ray", "X", 200.0, true)];
        assert_eq!(pick(&records, &q), Some(&records[0]));
        // With the artist in front as well, only that goes.
        assert_eq!(query("X - X-Ray", "X", None).title, "X-Ray");
    }

    #[test]
    fn no_title_means_no_query() {
        assert_eq!(Query::new(&track("  ", "Band"), None), None);
        assert_eq!(Query::new(&track("(Official Video)", "Band"), None), None);
    }

    #[test]
    fn get_needs_a_length_and_an_artist() {
        let q = query("Song", "Band", Some(131_875));
        let params = q.get_params().expect("params");
        assert!(params.contains(&("duration", "132".to_owned())));
        assert!(query("Café", "Beyoncé", Some(1_000)).get_params().is_some());
        assert_eq!(query("Song", "Band", None).get_params(), None);
        assert_eq!(query("Song", "", Some(1_000)).get_params(), None);
        // LRCLIB does not find Cyrillic names this way.
        assert_eq!(query("Внешность", "4n Way", Some(1_000)).get_params(), None);
        assert_eq!(
            query("Внешность", "4n Way", None).search_params(),
            vec![("q", "4n Way Внешность".to_owned())]
        );
    }

    #[test]
    fn get_only_takes_lengths_lrclib_accepts() {
        let duration = |ms| {
            let params = query("Song", "Band", Some(ms)).get_params()?;
            params.into_iter().find(|(name, _)| *name == "duration")
        };
        // The limits are on the rounded length.
        assert_eq!(duration(0), None);
        assert_eq!(duration(499), None);
        assert_eq!(duration(500), Some(("duration", "1".to_owned())));
        assert_eq!(duration(3_600_499), Some(("duration", "3600".to_owned())));
        assert_eq!(duration(3_600_500), None);
        assert_eq!(duration(4_000_000), None);
    }

    #[test]
    fn cache_keys_tell_names_without_letters_apart() {
        let key = |title, artist| query(title, artist, Some(100_000)).cache_key();
        assert_ne!(key("???", "Band"), key("!!!", "Band"));
        assert_ne!(key("Song", "!!!"), key("Song", "???"));
    }

    #[test]
    fn cache_keys_ignore_case_and_punctuation() {
        let a = query("Song!", "The Band", Some(200_400));
        let b = query("song", "the band", Some(199_600));
        assert_eq!(a.cache_key(), b.cache_key());
        assert_ne!(
            a.cache_key(),
            query("Song", "The Band", Some(210_000)).cache_key()
        );
        assert_eq!(a.cache_key().len(), 16);
    }

    #[test]
    fn reads_lyrics_from_a_record() {
        let synced = record("Song", "Band", 100.0, true).lyrics();
        assert!(matches!(synced, Some(Lyrics::Synced { lines }) if lines.len() == 2));
        let plain = record("Song", "Band", 100.0, false).lyrics();
        assert!(matches!(plain, Some(Lyrics::Plain { .. })));
        let empty = Record {
            plain_lyrics: None,
            synced_lyrics: None,
            instrumental: true,
            ..record("Song", "Band", 100.0, false)
        };
        assert_eq!(empty.lyrics(), Some(Lyrics::Instrumental));
        assert_eq!(
            Record {
                instrumental: false,
                ..empty
            }
            .lyrics(),
            None
        );
    }

    #[test]
    fn picks_timed_lyrics_of_the_same_recording() {
        let q = query("Song", "Band", Some(200_000));
        let records = vec![
            record("Song", "Band", 200.5, false),
            record("Song (Live)", "Band", 260.0, true),
            record("Song", "Band", 201.0, true),
            record("Song", "Other Band", 200.0, true),
            record("Another Song", "Band", 200.0, true),
        ];
        let best = pick(&records, &q).expect("a match");
        assert_eq!(best, &records[2]);
    }

    #[test]
    fn picks_only_the_same_song() {
        // A search for one song by an artist finds their others too.
        let q = query("Внешность", "4n Way", Some(132_953));
        let records = vec![
            record("Устал извиняться", "4n Way", 133.0, true),
            record("Внешность", "4n Way", 136.0, true),
            record("Внешность", "4n Way", 133.0, true),
        ];
        assert_eq!(pick(&records, &q), Some(&records[2]));
        // Bracketed parts do not stand in the way.
        let q = query("Song", "Band", Some(100_000));
        let feat = [record("Song (feat. Other)", "Band", 100.0, true)];
        assert_eq!(pick(&feat, &q), Some(&feat[0]));
    }

    #[test]
    fn matches_artists_credited_differently() {
        assert_eq!(artist_names("MAYOT and Toxi$"), vec!["mayot", "toxi"]);
        assert_eq!(artist_names("MAYOT, Toxi$"), vec!["mayot", "toxi"]);
        assert_eq!(artist_names("A feat. B & C"), vec!["a", "b", "c"]);
        let q = query("Song", "MAYOT and Toxi$", Some(100_000));
        let records = vec![
            record("Song", "Other", 100.0, true),
            record("Song", "MAYOT", 100.0, true),
        ];
        assert_eq!(pick(&records, &q), Some(&records[1]));
    }

    #[test]
    fn picks_only_the_same_artist_whatever_the_name() {
        for artist in ["X", "!!!", "x & X", "With"] {
            let q = query("Song", artist, Some(100_000));
            let other = [record("Song", "Other", 100.0, true)];
            assert_eq!(pick(&other, &q), None, "{artist}");
            let same = [record("Song", artist, 100.0, true)];
            assert_eq!(pick(&same, &q), Some(&same[0]), "{artist}");
        }
        assert_eq!(artist_names("Lil Nas X"), vec!["lil nas x"]);
        for credit in ["Lil Nas X & B", "Lil Nas X feat. B", "Lil Nas X with B"] {
            assert_eq!(artist_names(credit), vec!["lil nas x", "b"], "{credit}");
        }
        assert_eq!(artist_names("A x B"), vec!["a", "b"]);
    }

    #[test]
    fn picks_only_the_same_title_whatever_the_title() {
        for (title, other) in [
            ("(Intro)", "[Outro]"),
            ("???", "!!!"),
            ("(Intro)", "(Outro) [Live]"),
            ("...", "(Intro)"),
        ] {
            let q = query(title, "Band", Some(100_000));
            let wrong = [record(other, "Band", 100.0, true)];
            assert_eq!(pick(&wrong, &q), None, "{title} is not {other}");
            let right = [record(title, "Band", 100.0, true)];
            assert_eq!(pick(&right, &q), Some(&right[0]), "{title}");
        }
    }

    #[test]
    fn picks_nothing_of_another_length() {
        let q = query("Song", "Band", Some(200_000));
        assert_eq!(pick(&[record("Song", "Band", 230.0, true)], &q), None);
        // Without a length from the player, any length will do.
        let q = query("Song", "Band", None);
        assert!(pick(&[record("Song", "Band", 230.0, true)], &q).is_some());
    }

    #[test]
    fn reads_lrclib_json() {
        let json = r#"{"id":1,"name":"Song","trackName":"Song","artistName":"Band",
            "albumName":"Album","duration":200.0,"instrumental":false,
            "plainLyrics":"Hi","syncedLyrics":"[00:01.00] Hi"}"#;
        let record: Record = serde_json::from_str(json).expect("record");
        assert_eq!(
            record.lyrics(),
            Some(Lyrics::Synced {
                lines: vec![line(1_000, "Hi")]
            })
        );
        let missing: Record =
            serde_json::from_str(r#"{"trackName":"Song","artistName":"Band","syncedLyrics":null}"#)
                .expect("record");
        assert_eq!(missing.lyrics(), None);
    }

    #[test]
    fn serializes_lyrics_for_the_ui() {
        let lyrics = Lyrics::Synced {
            lines: vec![line(1_000, "Hi")],
        };
        assert_eq!(
            serde_json::to_value(&lyrics).expect("json"),
            serde_json::json!({"kind": "synced", "lines": [{"atMs": 1000, "text": "Hi"}]})
        );
    }

    #[test]
    fn misses_expire_and_finds_do_not() {
        let miss = CacheEntry {
            lyrics: None,
            fetched_at: 1_000,
        };
        assert!(miss.is_fresh(1_000 + MISS_TTL_SECS - 1));
        assert!(!miss.is_fresh(1_000 + MISS_TTL_SECS));
        let found = CacheEntry {
            lyrics: Some(Lyrics::Instrumental),
            fetched_at: 1_000,
        };
        assert!(found.is_fresh(u64::MAX));
    }

    #[test]
    fn caches_on_disk() {
        let dir = std::env::temp_dir().join(format!("islet-lyrics-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let cache = LyricsCache::new(&dir);
        let q = query("Song", "Band", Some(200_000));
        assert_eq!(cache.get(&q, 0), None);

        let entry = CacheEntry {
            lyrics: Some(Lyrics::Plain {
                text: "Hi".to_owned(),
            }),
            fetched_at: 5,
        };
        cache.put(&q, &entry).expect("write");
        assert_eq!(cache.get(&q, 10), Some(entry));

        fs::write(cache.path(&q), "not json").expect("write");
        assert_eq!(cache.get(&q, 10), None);
        let _ = fs::remove_dir_all(&dir);
    }
}
