use crate::model::{Playlist, Track};
use anyhow::{Context, Result};
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub volume: f32,
    pub data_saver: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            volume: 0.75,
            data_saver: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppData {
    pub library: Vec<Track>,
    pub playlists: Vec<Playlist>,
    pub settings: Settings,
}

#[derive(Debug, Clone)]
pub struct Storage {
    root: PathBuf,
}

impl Storage {
    pub fn new() -> Self {
        let root = ProjectDirs::from("com", "EchoMusicApp", "EchoMusic")
            .map(|directories| directories.data_local_dir().to_path_buf())
            .unwrap_or_else(|| {
                std::env::current_dir()
                    .unwrap_or_else(|_| PathBuf::from("."))
                    .join(".echo-music")
            });
        Self { root }
    }

    pub fn data_file(&self) -> PathBuf {
        self.root.join("library.json")
    }

    pub fn cache_dir(&self) -> PathBuf {
        self.root.join("downloads")
    }

    pub fn load(&self) -> AppData {
        let path = self.data_file();
        let Ok(contents) = fs::read(&path) else {
            return AppData::default();
        };
        serde_json::from_slice(&contents).unwrap_or_default()
    }

    pub fn save(&self, data: &AppData) -> Result<()> {
        fs::create_dir_all(&self.root)
            .with_context(|| format!("Cannot create {}", self.root.display()))?;
        let path = self.data_file();
        let temporary = path.with_extension("json.tmp");
        let bytes =
            serde_json::to_vec_pretty(data).context("Could not serialise the library database.")?;
        fs::write(&temporary, bytes)
            .with_context(|| format!("Cannot write {}", temporary.display()))?;
        if path.exists() {
            fs::remove_file(&path).with_context(|| format!("Cannot replace {}", path.display()))?;
        }
        fs::rename(&temporary, &path).with_context(|| format!("Cannot save {}", path.display()))?;
        Ok(())
    }

    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl Default for Storage {
    fn default() -> Self {
        Self::new()
    }
}
