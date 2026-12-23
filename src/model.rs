use lofty::file::AudioFile;
use lofty::prelude::{ItemKey, TaggedFileExt};
use lofty::probe::Probe;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrackSource {
    Local,
    Online,
    Downloaded,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_seconds: u64,
    pub path: Option<PathBuf>,
    pub source: TrackSource,
    pub url: Option<String>,
    pub thumbnail: Option<String>,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::from("Unknown title"),
            artist: String::from("Unknown artist"),
            album: String::new(),
            duration_seconds: 0,
            path: None,
            source: TrackSource::Local,
            url: None,
            thumbnail: None,
        }
    }
}

impl Track {
    pub fn from_local_path(path: &Path) -> Self {
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .unwrap_or("Unknown title");
        let (mut title, mut artist) = split_filename(stem);
        let mut album = String::new();
        let mut duration_seconds = 0;

        if let Ok(tagged_file) = Probe::open(path).and_then(|probe| probe.read()) {
            duration_seconds = tagged_file.properties().duration().as_secs();
            if let Some(tag) = tagged_file
                .primary_tag()
                .or_else(|| tagged_file.first_tag())
            {
                if let Some(value) = tag.get_string(ItemKey::TrackTitle) {
                    if !value.trim().is_empty() {
                        title = value.trim().to_owned();
                    }
                }
                if let Some(value) = tag.get_string(ItemKey::TrackArtist) {
                    if !value.trim().is_empty() {
                        artist = value.trim().to_owned();
                    }
                }
                if let Some(value) = tag.get_string(ItemKey::AlbumTitle) {
                    album = value.trim().to_owned();
                }
            }
        }

        let canonical_path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        Self {
            id: format!("local:{}", canonical_path.to_string_lossy()),
            title,
            artist,
            album,
            duration_seconds,
            path: Some(canonical_path),
            source: TrackSource::Local,
            url: None,
            thumbnail: None,
        }
    }

    pub fn online(
        id: String,
        title: String,
        artist: String,
        duration_seconds: u64,
        url: String,
        thumbnail: Option<String>,
    ) -> Self {
        Self {
            id: format!("yt:{id}"),
            title,
            artist,
            album: String::new(),
            duration_seconds,
            path: None,
            source: TrackSource::Online,
            url: Some(url),
            thumbnail,
        }
    }

    pub fn is_cached(&self) -> bool {
        self.path.as_ref().is_some_and(|path| path.is_file())
    }

    pub fn duration_label(&self) -> String {
        if self.duration_seconds == 0 {
            return "—:—".to_owned();
        }
        let minutes = self.duration_seconds / 60;
        let seconds = self.duration_seconds % 60;
        format!("{minutes}:{seconds:02}")
    }
}

fn split_filename(stem: &str) -> (String, String) {
    if let Some((artist, title)) = stem.split_once(" - ") {
        if !artist.trim().is_empty() && !title.trim().is_empty() {
            return (title.trim().to_owned(), artist.trim().to_owned());
        }
    }
    (stem.trim().to_owned(), "Unknown artist".to_owned())
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
}

impl Playlist {
    pub fn new(name: String) -> Self {
        let clean_name = name.trim().to_owned();
        let id = format!("playlist:{}", clean_name.to_lowercase());
        Self {
            id,
            name: clean_name,
            track_ids: Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_with_dash_splits_artist_and_title() {
        let (title, artist) = split_filename("IVE - Off The Record");
        assert_eq!(title, "Off The Record");
        assert_eq!(artist, "IVE");
    }

    #[test]
    fn filename_without_dash_uses_unknown_artist() {
        let (title, artist) = split_filename("song-name");
        assert_eq!(title, "song-name");
        assert_eq!(artist, "Unknown artist");
    }
}
