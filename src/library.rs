use crate::model::Track;
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use walkdir::WalkDir;

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "flac", "wav", "ogg"];

pub fn scan_folder(folder: &Path) -> Result<Vec<Track>> {
    anyhow::ensure!(
        folder.is_dir(),
        "The selected folder does not exist or is not a folder."
    );

    let mut tracks = Vec::new();
    let mut seen = HashSet::<PathBuf>::new();

    for entry in WalkDir::new(folder)
        .follow_links(false)
        .into_iter()
        .flatten()
    {
        if !entry.file_type().is_file() || !is_supported_audio(entry.path()) {
            continue;
        }
        let path = entry
            .path()
            .canonicalize()
            .unwrap_or_else(|_| entry.path().to_path_buf());
        if !seen.insert(path.clone()) {
            continue;
        }
        tracks.push(Track::from_local_path(&path));
    }

    tracks.sort_by(|left, right| {
        left.artist
            .to_lowercase()
            .cmp(&right.artist.to_lowercase())
            .then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
    });
    Ok(tracks)
}

pub fn merge_library(existing: &[Track], incoming: Vec<Track>) -> Vec<Track> {
    let mut merged = existing.to_vec();
    let mut known: HashSet<String> = merged.iter().map(|track| track.id.clone()).collect();
    for track in incoming {
        if known.insert(track.id.clone()) {
            merged.push(track);
        }
    }
    merged.sort_by(|left, right| {
        left.artist
            .to_lowercase()
            .cmp(&right.artist.to_lowercase())
            .then_with(|| left.title.to_lowercase().cmp(&right.title.to_lowercase()))
    });
    merged
}

pub fn filter_tracks<'a>(tracks: &'a [Track], query: &str) -> Vec<&'a Track> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return tracks.iter().collect();
    }
    tracks
        .iter()
        .filter(|track| {
            track.title.to_lowercase().contains(&query)
                || track.artist.to_lowercase().contains(&query)
                || track.album.to_lowercase().contains(&query)
        })
        .collect()
}

fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .map(|extension| AUDIO_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

pub fn format_track_count(count: usize) -> String {
    match count {
        1 => "1 track".to_owned(),
        count => format!("{count} tracks"),
    }
}

pub fn path_display(path: &Path) -> String {
    path.to_str()
        .unwrap_or("(path cannot be displayed)")
        .to_owned()
}

pub fn validate_audio_path(path: &Path) -> Result<PathBuf> {
    let canonical = path
        .canonicalize()
        .with_context(|| format!("Cannot open {}", path.display()))?;
    anyhow::ensure!(canonical.is_file(), "The selected path is not a file.");
    anyhow::ensure!(
        is_supported_audio(&canonical),
        "Unsupported audio file type."
    );
    Ok(canonical)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Track, TrackSource};

    fn track(id: &str, title: &str, artist: &str) -> Track {
        Track {
            id: id.to_owned(),
            title: title.to_owned(),
            artist: artist.to_owned(),
            album: String::new(),
            duration_seconds: 0,
            path: None,
            source: TrackSource::Local,
            url: None,
            thumbnail: None,
        }
    }

    #[test]
    fn merge_library_does_not_duplicate_ids() {
        let existing = vec![track("one", "One", "A")];
        let result = merge_library(
            &existing,
            vec![track("one", "One", "A"), track("two", "Two", "B")],
        );
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn search_matches_artist_and_title_case_insensitively() {
        let tracks = vec![
            track("one", "Off The Record", "IVE"),
            track("two", "Other", "TXT"),
        ];
        assert_eq!(filter_tracks(&tracks, "ive").len(), 1);
        assert_eq!(filter_tracks(&tracks, "OFF").len(), 1);
        assert_eq!(filter_tracks(&tracks, "not-found").len(), 0);
    }
}
