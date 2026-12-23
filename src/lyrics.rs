use anyhow::{Context, Result};
use reqwest::blocking::Client;
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricLine {
    pub at: Duration,
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct LyricsDocument {
    pub lines: Vec<LyricLine>,
    pub plain_text: String,
    pub synced: bool,
}

#[derive(Debug, Deserialize)]
struct LrclibResponse {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    lyrics: Option<String>,
}

pub fn parse_lrc(input: &str) -> Vec<LyricLine> {
    let mut lines = Vec::new();
    for raw_line in input.lines() {
        let mut rest = raw_line.trim();
        let mut timestamps = Vec::new();
        while let Some(after_open) = rest.strip_prefix('[') {
            let Some(close_index) = after_open.find(']') else {
                break;
            };
            let token = &after_open[..close_index];
            let Some(time) = parse_timestamp(token) else {
                break;
            };
            timestamps.push(time);
            rest = &after_open[close_index + 1..];
        }
        if timestamps.is_empty() || rest.trim().is_empty() {
            continue;
        }
        for at in timestamps {
            lines.push(LyricLine {
                at,
                text: rest.trim().to_owned(),
            });
        }
    }
    lines.sort_by_key(|line| line.at);
    lines
}

fn parse_timestamp(value: &str) -> Option<Duration> {
    let (minutes, seconds) = value.split_once(':')?;
    let minutes = minutes.parse::<u64>().ok()?;
    let (whole_seconds, fraction) = match seconds.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (seconds, "0"),
    };
    let whole_seconds = whole_seconds.parse::<u64>().ok()?;
    if whole_seconds >= 60 {
        return None;
    }
    let mut fraction_digits = fraction.chars().take(3).collect::<String>();
    if !fraction_digits
        .chars()
        .all(|character| character.is_ascii_digit())
    {
        return None;
    }
    while fraction_digits.len() < 3 {
        fraction_digits.push('0');
    }
    let milliseconds = fraction_digits.parse::<u64>().ok()?;
    Some(Duration::from_millis(
        minutes.saturating_mul(60_000) + whole_seconds * 1_000 + milliseconds,
    ))
}

pub fn fetch_lyrics(
    artist: &str,
    title: &str,
    album: &str,
    duration_seconds: u64,
) -> Result<LyricsDocument> {
    let client = Client::builder()
        .timeout(Duration::from_secs(12))
        .user_agent("EchoMusic-Windows/1.4.12")
        .build()
        .context("Could not initialise the lyrics network client.")?;
    let response = client
        .get("https://lrclib.net/api/get")
        .query(&[
            ("artist_name", artist),
            ("track_name", title),
            ("album_name", album),
        ])
        .query(&[("duration", duration_seconds.to_string())])
        .send()
        .context("Lyrics request failed. Check your internet connection.")?;
    let response = response
        .error_for_status()
        .context("No matching lyrics were found.")?;
    let payload: LrclibResponse = response
        .json()
        .context("The lyrics service returned an unexpected response.")?;

    if let Some(synced) = payload
        .synced_lyrics
        .filter(|value| !value.trim().is_empty())
    {
        let lines = parse_lrc(&synced);
        if !lines.is_empty() {
            return Ok(LyricsDocument {
                lines,
                plain_text: synced,
                synced: true,
            });
        }
    }
    let plain_text = payload.lyrics.unwrap_or_default();
    if plain_text.trim().is_empty() {
        anyhow::bail!("No lyrics were found for this track.");
    }
    Ok(LyricsDocument {
        lines: Vec::new(),
        plain_text,
        synced: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_lrc_and_orders_lines() {
        let lines = parse_lrc("[00:02.50]Second\n[00:01.20]First\n[ar:Example]\n");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].text, "First");
        assert_eq!(lines[0].at, Duration::from_millis(1_200));
        assert_eq!(lines[1].at, Duration::from_millis(2_500));
    }

    #[test]
    fn one_timestamp_can_be_repeated_for_multiple_lines() {
        let lines = parse_lrc("[00:01.2][00:03.45]Hello");
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].at, Duration::from_millis(1_200));
        assert_eq!(lines[1].at, Duration::from_millis(3_450));
    }

    #[test]
    fn ignores_invalid_and_metadata_lines() {
        assert!(parse_lrc("[ti:Title]\n[00:99.00]Bad time\nplain text").is_empty());
    }
}
