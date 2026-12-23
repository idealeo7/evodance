use crate::model::Track;
use anyhow::{Context, Result, bail};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct YtDlpClient {
    executable: PathBuf,
}

impl Default for YtDlpClient {
    fn default() -> Self {
        // Installed builds bundle yt-dlp beside FFmpeg in {app}\tools. Keep PATH
        // fallback support for developers running from a source checkout.
        let tool_name = if cfg!(windows) {
            "yt-dlp.exe"
        } else {
            "yt-dlp"
        };
        let bundled = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join("tools").join(tool_name)))
            .filter(|path| path.is_file());
        let executable = bundled.unwrap_or_else(|| PathBuf::from(tool_name));
        Self { executable }
    }
}

impl YtDlpClient {
    pub fn new(executable: impl Into<PathBuf>) -> Self {
        Self {
            executable: executable.into(),
        }
    }

    pub fn check_tools(&self) -> Result<String> {
        let output = Command::new(&self.executable)
            .args(["--version"])
            .output()
            .with_context(|| {
                format!(
                    "Could not run {}. Install yt-dlp and add it to PATH.",
                    self.executable.display()
                )
            })?;
        if !output.status.success() {
            bail!("yt-dlp did not start successfully.");
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    pub fn search(&self, query: &str) -> Result<Vec<Track>> {
        let query = query.trim();
        anyhow::ensure!(
            !query.is_empty(),
            "Type a song, artist, or album to search."
        );
        let search_term = format!("ytsearch12:{query}");
        let output = Command::new(&self.executable)
            .args([
                "--no-config",
                "--flat-playlist",
                "--dump-single-json",
                "--skip-download",
                "--no-warnings",
                "--no-progress",
                search_term.as_str(),
            ])
            .output()
            .context("Could not run yt-dlp. Install it and make sure it is on PATH.")?;
        if !output.status.success() {
            bail!(
                "Online search failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }

        let payload: Value = serde_json::from_slice(&output.stdout)
            .context("yt-dlp returned invalid search data.")?;
        let entries = payload
            .get("entries")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_else(|| vec![payload]);

        let tracks = entries
            .iter()
            .filter_map(parse_entry)
            .take(12)
            .collect::<Vec<_>>();
        Ok(tracks)
    }

    pub fn download_to_cache(&self, track: &Track, cache_dir: &Path) -> Result<PathBuf> {
        fs::create_dir_all(cache_dir)
            .with_context(|| format!("Cannot create cache directory {}", cache_dir.display()))?;
        let id = track.id.strip_prefix("yt:").unwrap_or(&track.id);
        let id = id
            .chars()
            .map(|character| {
                if "/\\:".contains(character) {
                    '_'
                } else {
                    character
                }
            })
            .collect::<String>();
        let expected_path = cache_dir.join(format!("{id}.mp3"));
        if expected_path.is_file() {
            return Ok(expected_path);
        }
        let url = track
            .url
            .as_deref()
            .context("This online result does not have a video URL.")?;
        let output_template = cache_dir.join("%(id)s.%(ext)s");
        let mut command = Command::new(&self.executable);
        command.args([
            "--no-config",
            "--no-playlist",
            "--extract-audio",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "0",
            "--no-warnings",
            "--no-progress",
        ]);
        // Tell the bundled yt-dlp exactly where its FFmpeg binaries live instead
        // of depending on a global Windows PATH configuration.
        if let Some(tool_dir) = self.executable.parent() {
            let ffmpeg_name = if cfg!(windows) {
                "ffmpeg.exe"
            } else {
                "ffmpeg"
            };
            if tool_dir.join(ffmpeg_name).is_file() {
                command.arg("--ffmpeg-location").arg(tool_dir);
            }
        }
        let output = command
            .arg("--output")
            .arg(output_template)
            .arg(url)
            .output()
            .context("Could not run yt-dlp to download audio.")?;
        if !output.status.success() {
            bail!(
                "Download failed. Check yt-dlp and FFmpeg are installed. {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }
        if expected_path.is_file() {
            return Ok(expected_path);
        }
        // yt-dlp may canonicalise the ID or select a fallback extension; pick a matching file safely.
        let prefix = format!("{id}.");
        for entry in fs::read_dir(cache_dir).context("Could not inspect the download cache.")? {
            let path = entry?.path();
            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name.starts_with(&prefix) && path.is_file())
            {
                return Ok(path);
            }
        }
        bail!("yt-dlp reported success but the expected audio file was not found.")
    }
}

fn parse_entry(value: &Value) -> Option<Track> {
    let id = value.get("id")?.as_str()?.trim();
    if id.is_empty() {
        return None;
    }
    let title = value
        .get("title")
        .and_then(Value::as_str)
        .unwrap_or("Untitled track")
        .to_owned();
    let artist = value
        .get("artist")
        .or_else(|| value.get("uploader"))
        .or_else(|| value.get("channel"))
        .and_then(Value::as_str)
        .unwrap_or("Unknown artist")
        .to_owned();
    let url = value
        .get("webpage_url")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            value
                .get("url")
                .and_then(Value::as_str)
                .filter(|url| url.starts_with("http"))
                .map(str::to_owned)
        })
        .unwrap_or_else(|| format!("https://music.youtube.com/watch?v={id}"));
    let duration_seconds = value
        .get("duration")
        .and_then(Value::as_f64)
        .unwrap_or(0.0)
        .max(0.0) as u64;
    let thumbnail = value
        .get("thumbnail")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| {
            value
                .get("thumbnails")
                .and_then(Value::as_array)
                .and_then(|items| items.last())
                .and_then(|item| item.get("url"))
                .and_then(Value::as_str)
                .map(str::to_owned)
        });
    Some(Track::online(
        id.to_owned(),
        title,
        artist,
        duration_seconds,
        url,
        thumbnail,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_flat_search_entry() {
        let value = json!({
            "id": "abc123",
            "title": "Song Title",
            "uploader": "Example Artist",
            "duration": 184,
            "webpage_url": "https://music.youtube.com/watch?v=abc123"
        });
        let track = parse_entry(&value).expect("a valid search entry should parse");
        assert_eq!(track.title, "Song Title");
        assert_eq!(track.artist, "Example Artist");
        assert_eq!(track.duration_seconds, 184);
        assert_eq!(track.id, "yt:abc123");
    }

    #[test]
    fn ignores_entries_without_ids() {
        assert!(parse_entry(&json!({"title":"Missing ID"})).is_none());
    }
}
