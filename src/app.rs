use crate::audio::Playback;
use crate::library::{filter_tracks, format_track_count, merge_library, scan_folder};
use crate::lyrics::{LyricsDocument, fetch_lyrics};
use crate::model::{Playlist, Track, TrackSource};
use crate::online::YtDlpClient;
use crate::storage::{AppData, Settings, Storage};
use eframe::egui::{self, Align, Color32, Layout, RichText, Sense, Stroke, Vec2};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    Explore,
    Library,
    Downloads,
    Queue,
    Lyrics,
    Settings,
    Podcasts,
}

impl Page {
    fn title(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Explore => "Explore",
            Page::Library => "Your library",
            Page::Downloads => "Downloads",
            Page::Queue => "Up next",
            Page::Lyrics => "Lyrics",
            Page::Settings => "Settings",
            Page::Podcasts => "Podcasts",
        }
    }
}

enum WorkerMessage {
    SearchDone(Result<Vec<Track>, String>),
    DownloadDone {
        track: Track,
        result: Result<PathBuf, String>,
        auto_play: bool,
    },
    LyricsDone(Result<LyricsDocument, String>),
}

pub struct EchoApp {
    storage: Storage,
    library: Vec<Track>,
    playlists: Vec<Playlist>,
    settings: Settings,
    queue: Vec<Track>,
    queue_index: Option<usize>,
    search_query: String,
    search_results: Vec<Track>,
    page: Page,
    player: Option<Playback>,
    now_playing: Option<Track>,
    lyrics: Option<LyricsDocument>,
    playlist_name: String,
    selected_playlist: Option<usize>,
    status: String,
    last_error: Option<String>,
    searching: bool,
    downloading: bool,
    worker_tx: Sender<WorkerMessage>,
    worker_rx: Receiver<WorkerMessage>,
    last_position: f32,
    last_duration: f32,
}

impl EchoApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(16, 18, 24);
        visuals.window_fill = Color32::from_rgb(21, 23, 31);
        visuals.extreme_bg_color = Color32::from_rgb(10, 11, 15);
        visuals.faint_bg_color = Color32::from_rgb(29, 32, 42);
        visuals.selection.bg_fill = Color32::from_rgb(122, 96, 235);
        visuals.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        cc.egui_ctx.set_visuals(visuals);

        let storage = Storage::new();
        let saved = storage.load();
        let library = saved
            .library
            .into_iter()
            .filter(|track| track.path.as_ref().is_some_and(|path| path.is_file()))
            .collect();
        let (worker_tx, worker_rx) = mpsc::channel();

        Self {
            storage,
            library,
            playlists: saved.playlists,
            settings: saved.settings,
            queue: Vec::new(),
            queue_index: None,
            search_query: String::new(),
            search_results: Vec::new(),
            page: Page::Home,
            player: None,
            now_playing: None,
            lyrics: None,
            playlist_name: String::new(),
            selected_playlist: None,
            status: "Ready".to_owned(),
            last_error: None,
            searching: false,
            downloading: false,
            worker_tx,
            worker_rx,
            last_position: 0.0,
            last_duration: 0.0,
        }
    }

    fn app_data(&self) -> AppData {
        AppData {
            library: self.library.clone(),
            playlists: self.playlists.clone(),
            settings: self.settings.clone(),
        }
    }

    fn persist(&mut self) {
        match self.storage.save(&self.app_data()) {
            Ok(()) => self.last_error = None,
            Err(error) => self.last_error = Some(format!("Could not save your library: {error:#}")),
        }
    }

    fn import_folder(&mut self) {
        let Some(folder) = rfd::FileDialog::new()
            .set_title("Choose your music folder")
            .pick_folder()
        else {
            return;
        };
        self.status = format!("Scanning {}…", folder.display());
        match scan_folder(&folder) {
            Ok(found) => {
                let count = found.len();
                self.library = merge_library(&self.library, found);
                self.status = format!("Imported {count} tracks from {}", folder.display());
                self.persist();
            }
            Err(error) => self.last_error = Some(format!("Library scan failed: {error:#}")),
        }
    }

    fn begin_online_search(&mut self) {
        let query = self.search_query.trim().to_owned();
        if query.is_empty() {
            self.last_error = Some("Type a song, artist, or album first.".to_owned());
            return;
        }
        self.searching = true;
        self.page = Page::Explore;
        self.status = "Searching online…".to_owned();
        let tx = self.worker_tx.clone();
        thread::spawn(move || {
            let result = YtDlpClient::default()
                .search(&query)
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(WorkerMessage::SearchDone(result));
        });
    }

    fn enqueue_and_play(&mut self, track: Track, source_queue: Vec<Track>) {
        if !source_queue.is_empty() {
            self.queue = source_queue;
            self.queue_index = self
                .queue
                .iter()
                .position(|candidate| candidate.id == track.id);
        }
        self.play_or_download(track, true);
    }

    fn play_or_download(&mut self, track: Track, auto_play: bool) {
        if let Some(path) = track.path.as_ref().filter(|path| path.is_file()).cloned() {
            self.start_local_playback(track, path);
            return;
        }
        if track.source == TrackSource::Online {
            self.start_download(track, auto_play);
            return;
        }
        self.last_error =
            Some("The audio file no longer exists. Re-scan your library to locate it.".to_owned());
    }

    fn start_local_playback(&mut self, track: Track, path: PathBuf) {
        match Playback::open(&path, self.settings.volume) {
            Ok(playback) => {
                self.last_duration = playback
                    .duration()
                    .map(|duration| duration.as_secs_f32())
                    .unwrap_or(track.duration_seconds as f32);
                self.last_position = 0.0;
                self.player = Some(playback);
                self.now_playing = Some(track.clone());
                self.status = format!("Now playing · {}", track.title);
                self.last_error = None;
                self.lyrics = None;
            }
            Err(error) => self.last_error = Some(format!("Playback failed: {error:#}")),
        }
    }

    fn start_download(&mut self, track: Track, auto_play: bool) {
        if self.downloading {
            self.status = "A download is already running. Please wait for it to finish.".to_owned();
            return;
        }
        let cache_dir = self.storage.cache_dir();
        let worker_track = track.clone();
        let tx = self.worker_tx.clone();
        self.downloading = true;
        self.status = format!("Preparing audio · {}", track.title);
        thread::spawn(move || {
            let result = YtDlpClient::default()
                .download_to_cache(&worker_track, &cache_dir)
                .map_err(|error| format!("{error:#}"));
            let _ = tx.send(WorkerMessage::DownloadDone {
                track: worker_track,
                result,
                auto_play,
            });
        });
    }

    fn next_track(&mut self) {
        let Some(index) = self.queue_index else {
            return;
        };
        if self.queue.is_empty() || index + 1 >= self.queue.len() {
            self.status = "End of queue".to_owned();
            return;
        }
        let next_index = index + 1;
        let track = self.queue[next_index].clone();
        self.queue_index = Some(next_index);
        self.play_or_download(track, true);
    }

    fn previous_track(&mut self) {
        let Some(index) = self.queue_index else {
            return;
        };
        if self.queue.is_empty() {
            return;
        }
        let previous_index = index.saturating_sub(1);
        let track = self.queue[previous_index].clone();
        self.queue_index = Some(previous_index);
        self.play_or_download(track, true);
    }

    fn load_lyrics(&mut self) {
        let Some(track) = self.now_playing.clone() else {
            self.last_error = Some("Play a track before loading lyrics.".to_owned());
            return;
        };
        self.page = Page::Lyrics;
        self.status = format!("Looking for lyrics · {}", track.title);
        let tx = self.worker_tx.clone();
        thread::spawn(move || {
            let result = fetch_lyrics(
                &track.artist,
                &track.title,
                &track.album,
                track.duration_seconds,
            )
            .map_err(|error| format!("{error:#}"));
            let _ = tx.send(WorkerMessage::LyricsDone(result));
        });
    }

    fn poll_workers(&mut self) {
        while let Ok(message) = self.worker_rx.try_recv() {
            match message {
                WorkerMessage::SearchDone(result) => {
                    self.searching = false;
                    match result {
                        Ok(tracks) => {
                            self.status = format!("Found {} online results", tracks.len());
                            self.search_results = tracks;
                            self.last_error = None;
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
                WorkerMessage::DownloadDone {
                    mut track,
                    result,
                    auto_play,
                } => {
                    self.downloading = false;
                    match result {
                        Ok(path) => {
                            track.path = Some(path.clone());
                            track.source = TrackSource::Downloaded;
                            let already_in_library =
                                self.library.iter().any(|item| item.id == track.id);
                            if !already_in_library {
                                self.library.push(track.clone());
                            } else if let Some(item) =
                                self.library.iter_mut().find(|item| item.id == track.id)
                            {
                                item.path = Some(path.clone());
                                item.source = TrackSource::Downloaded;
                            }
                            self.status = format!("Downloaded · {}", track.title);
                            self.last_error = None;
                            self.persist();
                            if auto_play {
                                self.start_local_playback(track, path);
                            }
                        }
                        Err(error) => self.last_error = Some(error),
                    }
                }
                WorkerMessage::LyricsDone(result) => match result {
                    Ok(document) => {
                        self.lyrics = Some(document);
                        self.status = "Lyrics loaded".to_owned();
                        self.last_error = None;
                    }
                    Err(error) => self.last_error = Some(error),
                },
            }
        }
    }

    fn sidebar(&mut self, ctx: &egui::Context) {
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(205.0)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(13, 15, 20))
                    .inner_margin(egui::Margin::same(16)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("◉")
                            .size(28.0)
                            .color(Color32::from_rgb(165, 145, 255)),
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new("ECHO MUSIC").strong().size(14.0));
                        ui.label(
                            RichText::new("WINDOWS · RUST")
                                .size(9.0)
                                .color(Color32::GRAY),
                        );
                    });
                });
                ui.add_space(24.0);
                ui.label(
                    RichText::new("YOUR SPACE")
                        .size(10.0)
                        .strong()
                        .color(Color32::GRAY),
                );
                ui.add_space(7.0);
                for page in [
                    Page::Home,
                    Page::Explore,
                    Page::Library,
                    Page::Downloads,
                    Page::Queue,
                    Page::Lyrics,
                ] {
                    let active = self.page == page;
                    let text = if active {
                        RichText::new(format!("●   {}", page.title()))
                            .color(Color32::WHITE)
                            .strong()
                    } else {
                        RichText::new(format!("○   {}", page.title()))
                            .color(Color32::from_rgb(176, 181, 194))
                    };
                    if ui
                        .add_sized(
                            [172.0, 35.0],
                            egui::Button::new(text).fill(if active {
                                Color32::from_rgb(54, 45, 88)
                            } else {
                                Color32::TRANSPARENT
                            }),
                        )
                        .clicked()
                    {
                        self.page = page;
                    }
                }
                ui.add_space(16.0);
                ui.label(
                    RichText::new("MORE")
                        .size(10.0)
                        .strong()
                        .color(Color32::GRAY),
                );
                ui.add_space(7.0);
                for page in [Page::Podcasts, Page::Settings] {
                    let active = self.page == page;
                    if ui
                        .add_sized(
                            [172.0, 35.0],
                            egui::Button::new(
                                RichText::new(format!(
                                    "{}   {}",
                                    if active { "●" } else { "○" },
                                    page.title()
                                ))
                                .color(if active {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(176, 181, 194)
                                }),
                            )
                            .fill(if active {
                                Color32::from_rgb(54, 45, 88)
                            } else {
                                Color32::TRANSPARENT
                            }),
                        )
                        .clicked()
                    {
                        self.page = page;
                    }
                }
                ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new("v1.4.12 · PORT IN PROGRESS")
                            .size(9.0)
                            .color(Color32::GRAY),
                    );
                    ui.label(
                        RichText::new(format_track_count(self.library.len()))
                            .size(11.0)
                            .color(Color32::LIGHT_GRAY),
                    );
                });
            });
    }

    fn top_bar(&mut self, ctx: &egui::Context) {
        let mut do_online_search = false;
        let mut do_local_search = false;
        egui::TopBottomPanel::top("top_bar")
            .frame(egui::Frame::NONE.inner_margin(egui::Margin {
                left: 24,
                right: 24,
                top: 16,
                bottom: 10,
            }))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(RichText::new(self.page.title()).size(25.0).strong());
                    ui.add_space(18.0);
                    ui.add_sized(
                        [260.0, 34.0],
                        egui::TextEdit::singleline(&mut self.search_query)
                            .hint_text("Search songs, artists, albums…"),
                    );
                    if ui.button("Search library").clicked() {
                        do_local_search = true;
                    }
                    let online_button = ui.add_enabled(
                        !self.searching,
                        egui::Button::new(if self.searching {
                            "Searching…"
                        } else {
                            "Search online ↗"
                        }),
                    );
                    if online_button.clicked() {
                        do_online_search = true;
                    }
                    if ui.button("＋ Import folder").clicked() {
                        self.import_folder();
                    }
                });
            });
        if do_local_search {
            self.page = Page::Library;
        }
        if do_online_search {
            self.begin_online_search();
        }
    }

    fn content(&mut self, ctx: &egui::Context) {
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.inner_margin(egui::Margin::symmetric(24, 10)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| match self.page {
                        Page::Home => self.home_page(ui),
                        Page::Explore => self.explore_page(ui),
                        Page::Library => self.library_page(ui),
                        Page::Downloads => self.downloads_page(ui),
                        Page::Queue => self.queue_page(ui),
                        Page::Lyrics => self.lyrics_page(ui),
                        Page::Settings => self.settings_page(ui),
                        Page::Podcasts => self.podcasts_page(ui),
                    });
            });
    }

    fn home_page(&mut self, ui: &mut egui::Ui) {
        egui::Frame::new()
            .fill(Color32::from_rgb(36, 31, 61))
            .stroke(Stroke::new(1.0, Color32::from_rgb(78, 65, 119)))
            .corner_radius(egui::CornerRadius::same(18))
            .inner_margin(egui::Margin::same(24))
            .show(ui, |ui| {
                ui.label(
                    RichText::new("YOUR MUSIC, YOUR WAY")
                        .strong()
                        .size(11.0)
                        .color(Color32::from_rgb(190, 178, 255)),
                );
                ui.add_space(8.0);
                ui.label(
                    RichText::new("A calmer place to listen.")
                        .size(30.0)
                        .strong(),
                );
                ui.label(
                    RichText::new(
                        "Build your library, play local audio, and explore online music.",
                    )
                    .size(14.0)
                    .color(Color32::from_rgb(208, 205, 220)),
                );
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    if ui.button("＋  Import music folder").clicked() {
                        self.import_folder();
                    }
                    if ui.button("⌕  Explore music").clicked() {
                        self.page = Page::Explore;
                    }
                    if ui.button("♫  Open library").clicked() {
                        self.page = Page::Library;
                    }
                });
            });
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            self.stat_card(
                ui,
                "LIBRARY",
                &self.library.len().to_string(),
                "songs ready to play",
            );
            self.stat_card(
                ui,
                "PLAYLISTS",
                &self.playlists.len().to_string(),
                "your collections",
            );
            let downloaded = self
                .library
                .iter()
                .filter(|track| track.source == TrackSource::Downloaded)
                .count();
            self.stat_card(
                ui,
                "DOWNLOADS",
                &downloaded.to_string(),
                "available offline",
            );
        });
        ui.add_space(24.0);
        ui.horizontal(|ui| {
            ui.heading("Recently added");
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if ui.link("View library →").clicked() {
                    self.page = Page::Library;
                }
            });
        });
        ui.add_space(8.0);
        let recent = self
            .library
            .iter()
            .rev()
            .take(8)
            .cloned()
            .collect::<Vec<_>>();
        if recent.is_empty() {
            self.empty_state(
                ui,
                "Your library is waiting",
                "Import a folder with MP3, FLAC, WAV, OGG, or M4A audio to get started.",
            );
        } else {
            self.track_table(ui, recent, true);
        }
        ui.add_space(24.0);
        ui.label(
            RichText::new("PORTING NOTE")
                .size(10.0)
                .strong()
                .color(Color32::from_rgb(184, 169, 255)),
        );
        ui.label(RichText::new("This is the first Windows/Rust implementation slice. Check PORTING_STATUS.md for features that still need a full port from Android v1.4.12.").color(Color32::GRAY).size(12.0));
    }

    fn stat_card(&self, ui: &mut egui::Ui, heading: &str, value: &str, caption: &str) {
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(24, 27, 35))
            .corner_radius(egui::CornerRadius::same(12))
            .inner_margin(egui::Margin::same(14))
            .show(ui, |ui| {
                ui.set_min_width(130.0);
                ui.label(
                    RichText::new(heading)
                        .size(10.0)
                        .strong()
                        .color(Color32::GRAY),
                );
                ui.label(RichText::new(value).size(25.0).strong());
                ui.label(RichText::new(caption).size(10.0).color(Color32::GRAY));
            });
    }

    fn explore_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Search results from yt-dlp's YouTube Music/YouTube search support.")
                .color(Color32::GRAY),
        );
        ui.add_space(10.0);
        if self.searching {
            ui.spinner();
            ui.label("Searching online…");
        } else if self.search_results.is_empty() {
            self.empty_state(ui, "Find your next song", "Enter a query above and choose Search online. Installed builds include yt-dlp; source builds can use yt-dlp from PATH.");
        } else {
            let results = self.search_results.clone();
            for track in results {
                ui.horizontal(|ui| {
                    self.art_tile(ui, &track.title);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&track.title).strong());
                        ui.label(
                            RichText::new(format!(
                                "{}  ·  {}",
                                track.artist,
                                track.duration_label()
                            ))
                            .color(Color32::GRAY)
                            .size(12.0),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("↓ Download").clicked() {
                            self.start_download(track.clone(), false);
                        }
                        if ui.button("▶ Play").clicked() {
                            self.enqueue_and_play(track.clone(), self.search_results.clone());
                        }
                    });
                });
                ui.add_space(4.0);
                ui.separator();
            }
        }
    }

    fn library_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(format_track_count(self.library.len())).color(Color32::GRAY));
            if ui.button("＋ Add playlist").clicked() {
                self.playlist_name = "New playlist".to_owned();
            }
            if ui.button("↻ Rescan folder").clicked() {
                self.import_folder();
            }
        });
        if !self.playlist_name.is_empty() {
            ui.horizontal(|ui| {
                ui.add_sized(
                    [240.0, 28.0],
                    egui::TextEdit::singleline(&mut self.playlist_name).hint_text("Playlist name"),
                );
                if ui.button("Create").clicked() {
                    let name = self.playlist_name.trim().to_owned();
                    if !name.is_empty()
                        && !self
                            .playlists
                            .iter()
                            .any(|list| list.name.eq_ignore_ascii_case(&name))
                    {
                        self.playlists.push(Playlist::new(name));
                        self.persist();
                    }
                    self.playlist_name.clear();
                }
                if ui.button("Cancel").clicked() {
                    self.playlist_name.clear();
                }
            });
        }
        if !self.playlists.is_empty() {
            ui.add_space(8.0);
            ui.label(RichText::new("Playlists").strong());
            ui.horizontal_wrapped(|ui| {
                for (index, playlist) in self.playlists.iter().enumerate() {
                    let selected = self.selected_playlist == Some(index);
                    if ui
                        .selectable_label(
                            selected,
                            format!("♫ {} ({})", playlist.name, playlist.track_ids.len()),
                        )
                        .clicked()
                    {
                        self.selected_playlist = Some(index);
                    }
                }
                if ui.button("Show all songs").clicked() {
                    self.selected_playlist = None;
                }
            });
        }
        ui.add_space(12.0);
        let mut tracks = filter_tracks(&self.library, &self.search_query)
            .into_iter()
            .cloned()
            .collect::<Vec<_>>();
        if let Some(selected) = self.selected_playlist {
            if let Some(playlist) = self.playlists.get(selected) {
                tracks.retain(|track| playlist.track_ids.contains(&track.id));
            }
        }
        if tracks.is_empty() {
            self.empty_state(
                ui,
                "No matching music",
                "Try a different search or import another music folder.",
            );
        } else {
            self.track_table(ui, tracks, true);
        }
    }

    fn downloads_page(&mut self, ui: &mut egui::Ui) {
        let tracks = self
            .library
            .iter()
            .filter(|track| track.source == TrackSource::Downloaded && track.is_cached())
            .cloned()
            .collect::<Vec<_>>();
        ui.label(
            RichText::new("Downloaded audio is stored in the app's local data folder.")
                .color(Color32::GRAY),
        );
        ui.add_space(12.0);
        if tracks.is_empty() {
            self.empty_state(ui, "No downloads yet", "Search online, then select Download on a result. Installed builds include yt-dlp and FFmpeg.");
        } else {
            self.track_table(ui, tracks, false);
        }
    }

    fn queue_page(&mut self, ui: &mut egui::Ui) {
        ui.label(
            RichText::new(format!("{} in the current queue", self.queue.len()))
                .color(Color32::GRAY),
        );
        ui.add_space(10.0);
        if self.queue.is_empty() {
            self.empty_state(
                ui,
                "Your queue is empty",
                "Play a song from your library or search results to create a queue.",
            );
        } else {
            let queue = self.queue.clone();
            for (index, track) in queue.into_iter().enumerate() {
                let current = self.queue_index == Some(index);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(if current { "▶" } else { "♫" }).color(if current {
                            Color32::from_rgb(178, 153, 255)
                        } else {
                            Color32::GRAY
                        }),
                    );
                    ui.vertical(|ui| {
                        ui.label(RichText::new(&track.title).strong().color(if current {
                            Color32::from_rgb(197, 180, 255)
                        } else {
                            Color32::WHITE
                        }));
                        ui.label(RichText::new(&track.artist).size(12.0).color(Color32::GRAY));
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button("Play").clicked() {
                            self.queue_index = Some(index);
                            self.play_or_download(track.clone(), true);
                        }
                    });
                });
                ui.separator();
            }
        }
    }

    fn lyrics_page(&mut self, ui: &mut egui::Ui) {
        if let Some(track) = &self.now_playing {
            ui.label(RichText::new(&track.title).size(21.0).strong());
            ui.label(RichText::new(&track.artist).color(Color32::GRAY));
        }
        ui.add_space(12.0);
        if ui.button("⌕  Find synchronized lyrics").clicked() {
            self.load_lyrics();
        }
        ui.add_space(12.0);
        if let Some(document) = self.lyrics.clone() {
            if document.synced {
                let position = self
                    .player
                    .as_ref()
                    .map(|player| player.position().as_secs_f32())
                    .unwrap_or(self.last_position);
                let current_index = document
                    .lines
                    .iter()
                    .rposition(|line| line.at.as_secs_f32() <= position);
                for (index, line) in document.lines.iter().enumerate() {
                    let active = Some(index) == current_index;
                    ui.add_space(4.0);
                    let text = RichText::new(&line.text)
                        .size(if active { 22.0 } else { 17.0 })
                        .color(if active {
                            Color32::from_rgb(204, 190, 255)
                        } else {
                            Color32::from_rgb(145, 149, 164)
                        });
                    ui.label(if active { text.strong() } else { text });
                }
            } else {
                ui.label(RichText::new("Plain lyrics").color(Color32::GRAY));
                ui.add_space(6.0);
                ui.label(&document.plain_text);
            }
        } else {
            self.empty_state(ui, "Lyrics, in time", "Use Find synchronized lyrics while a track is playing. Lyrics are retrieved from LRCLIB when available.");
        }
    }

    fn settings_page(&mut self, ui: &mut egui::Ui) {
        ui.heading("Playback");
        ui.label("These settings are saved on this Windows account.");
        ui.add_space(12.0);
        ui.horizontal(|ui| {
            ui.label("Default volume");
            let response =
                ui.add(egui::Slider::new(&mut self.settings.volume, 0.0..=1.0).show_value(true));
            if response.changed() {
                if let Some(player) = &self.player {
                    player.set_volume(self.settings.volume);
                }
                self.persist();
            }
        });
        if ui
            .checkbox(
                &mut self.settings.data_saver,
                "Data saver (preference only in this first port slice)",
            )
            .changed()
        {
            self.persist();
        }
        ui.add_space(20.0);
        ui.heading("Online tools");
        ui.label("Installed builds bundle yt-dlp and FFmpeg. Source builds can use tools installed on PATH.");
        if ui.button("Check yt-dlp").clicked() {
            match YtDlpClient::default().check_tools() {
                Ok(version) => {
                    self.status = format!("yt-dlp {version} detected");
                    self.last_error = None;
                }
                Err(error) => self.last_error = Some(format!("{error:#}")),
            }
        }
        ui.add_space(20.0);
        ui.heading("App data");
        ui.label(self.storage.root().display().to_string());
        ui.label(RichText::new("Library paths and playlists are stored locally. Audio downloads stay in the Downloads subfolder.").color(Color32::GRAY));
        ui.add_space(20.0);
        ui.heading("Port status");
        ui.label("This is not yet a feature-identical release. Read PORTING_STATUS.md before relying on Android-only features.");
    }

    fn podcasts_page(&mut self, ui: &mut egui::Ui) {
        self.empty_state(ui, "Podcasts are still being ported", "Podcast browsing and episode-progress synchronization exist in the Android source but are not implemented in this first Windows/Rust slice.");
        if ui.link("View feature parity checklist →").clicked() {
            self.status =
                "Open PORTING_STATUS.md from the project folder to view the remaining port work."
                    .to_owned();
        }
    }

    fn track_table(&mut self, ui: &mut egui::Ui, tracks: Vec<Track>, show_playlist_action: bool) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("TRACK")
                    .size(10.0)
                    .strong()
                    .color(Color32::GRAY),
            );
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(
                    RichText::new("DURATION")
                        .size(10.0)
                        .strong()
                        .color(Color32::GRAY),
                );
            });
        });
        ui.separator();
        for track in tracks {
            ui.horizontal(|ui| {
                self.art_tile(ui, &track.title);
                ui.vertical(|ui| {
                    ui.label(RichText::new(&track.title).strong());
                    ui.label(
                        RichText::new(if track.album.is_empty() {
                            track.artist.clone()
                        } else {
                            format!("{} · {}", track.artist, track.album)
                        })
                        .color(Color32::GRAY)
                        .size(12.0),
                    );
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(track.duration_label())
                            .color(Color32::GRAY)
                            .size(12.0),
                    );
                    if show_playlist_action
                        && !self.playlists.is_empty()
                        && ui.button("＋ Playlist").clicked()
                    {
                        let selected = self.selected_playlist.unwrap_or(0);
                        let mut changed = false;
                        if let Some(playlist) = self.playlists.get_mut(selected) {
                            if !playlist.track_ids.contains(&track.id) {
                                playlist.track_ids.push(track.id.clone());
                                changed = true;
                            }
                        }
                        if changed {
                            self.persist();
                        }
                    }
                    if ui.button("▶").clicked() {
                        let queue = tracks_for_queue(&self.library, &self.search_results, &track);
                        self.enqueue_and_play(track.clone(), queue);
                    }
                });
            });
            ui.add_space(5.0);
            ui.separator();
        }
    }

    fn art_tile(&self, ui: &mut egui::Ui, title: &str) {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(38.0, 38.0), Sense::hover());
        let hash = title.bytes().fold(0_u32, |accumulator, byte| {
            accumulator.wrapping_mul(31).wrapping_add(byte as u32)
        });
        let palette = [
            Color32::from_rgb(95, 73, 157),
            Color32::from_rgb(49, 105, 135),
            Color32::from_rgb(139, 69, 111),
            Color32::from_rgb(64, 115, 92),
            Color32::from_rgb(147, 95, 54),
        ];
        ui.painter().rect_filled(
            rect,
            egui::CornerRadius::same(8),
            palette[(hash as usize) % palette.len()],
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "♫",
            egui::FontId::proportional(20.0),
            Color32::WHITE,
        );
    }

    fn empty_state(&self, ui: &mut egui::Ui, title: &str, description: &str) {
        ui.add_space(28.0);
        egui::Frame::group(ui.style())
            .fill(Color32::from_rgb(22, 25, 33))
            .corner_radius(egui::CornerRadius::same(15))
            .inner_margin(egui::Margin::same(26))
            .show(ui, |ui| {
                ui.set_min_width(300.0);
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new("♫")
                            .size(32.0)
                            .color(Color32::from_rgb(167, 145, 255)),
                    );
                    ui.add_space(6.0);
                    ui.label(RichText::new(title).size(19.0).strong());
                    ui.add_space(5.0);
                    ui.label(RichText::new(description).color(Color32::GRAY));
                });
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("status_bar")
            .frame(egui::Frame::NONE.inner_margin(egui::Margin { left: 120, right: 18, top: 2, bottom: 2 }))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("●").color(if self.last_error.is_some() { Color32::from_rgb(230, 100, 110) } else { Color32::from_rgb(108, 206, 153) }).size(10.0));
                    ui.label(RichText::new(self.last_error.as_deref().unwrap_or(&self.status)).size(10.0).color(Color32::GRAY));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.link("Port status").clicked() {
                            self.page = Page::Settings;
                            self.status = "Open PORTING_STATUS.md in the project folder to view the full feature checklist.".to_owned();
                        }
                    });
                });
            });
    }

    fn player_bar(&mut self, ctx: &egui::Context) {
        egui::TopBottomPanel::bottom("player_bar")
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(12, 14, 18))
                    .inner_margin(egui::Margin {
                        left: 18,
                        right: 18,
                        top: 10,
                        bottom: 10,
                    }),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let track = self.now_playing.clone();
                    if let Some(track) = track {
                        self.art_tile(ui, &track.title);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(track.title).strong());
                            ui.label(RichText::new(track.artist).size(11.0).color(Color32::GRAY));
                        });
                    } else {
                        ui.label(
                            RichText::new("♫")
                                .size(24.0)
                                .color(Color32::from_rgb(167, 145, 255)),
                        );
                        ui.vertical(|ui| {
                            ui.label(RichText::new("Nothing playing").strong());
                            ui.label(
                                RichText::new("Choose a track to begin")
                                    .size(11.0)
                                    .color(Color32::GRAY),
                            );
                        });
                    }
                    ui.with_layout(
                        Layout::centered_and_justified(egui::Direction::LeftToRight),
                        |ui| {
                            ui.horizontal(|ui| {
                                if ui.button("|◀").clicked() {
                                    self.previous_track();
                                }
                                let paused = self
                                    .player
                                    .as_ref()
                                    .map(Playback::is_paused)
                                    .unwrap_or(true);
                                let play_label = if paused { "▶" } else { "Ⅱ" };
                                if ui
                                    .add_sized(
                                        [42.0, 34.0],
                                        egui::Button::new(RichText::new(play_label).size(18.0)),
                                    )
                                    .clicked()
                                {
                                    if let Some(player) = &self.player {
                                        player.toggle_pause();
                                    }
                                }
                                if ui.button("▶| ").clicked() {
                                    self.next_track();
                                }
                            });
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(RichText::new("VOL").size(10.0).color(Color32::GRAY));
                        let volume = ui.add(
                            egui::Slider::new(&mut self.settings.volume, 0.0..=1.0)
                                .show_value(false)
                                .fixed_decimals(2),
                        );
                        if volume.changed() {
                            if let Some(player) = &self.player {
                                player.set_volume(self.settings.volume);
                            }
                            self.persist();
                        }
                        if ui.button("♫ Lyrics").clicked() {
                            self.page = Page::Lyrics;
                        }
                    });
                });
                if self.player.is_some() {
                    let position = self
                        .player
                        .as_ref()
                        .map(|player| player.position().as_secs_f32())
                        .unwrap_or(0.0);
                    let duration = self
                        .player
                        .as_ref()
                        .and_then(Playback::duration)
                        .map(|duration| duration.as_secs_f32())
                        .unwrap_or(self.last_duration)
                        .max(1.0);
                    self.last_position = position.min(duration);
                    self.last_duration = duration;
                    let mut target = self.last_position;
                    let response = ui.add(
                        egui::Slider::new(&mut target, 0.0..=duration)
                            .show_value(false)
                            .trailing_fill(true),
                    );
                    if response.changed() {
                        if let Some(player) = &self.player {
                            if let Err(error) =
                                player.seek(Duration::from_secs_f32(target.max(0.0)))
                            {
                                self.last_error = Some(format!("Seek failed: {error:#}"));
                            }
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format_time(self.last_position))
                                .size(10.0)
                                .color(Color32::GRAY),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            ui.label(
                                RichText::new(format_time(duration))
                                    .size(10.0)
                                    .color(Color32::GRAY),
                            );
                        });
                    });
                }
            });
    }
}

impl eframe::App for EchoApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_workers();
        if self.player.as_ref().is_some_and(Playback::is_empty) {
            self.player = None;
            self.next_track();
        }
        // egui panels are laid out from the outer panels inward: top/bottom first,
        // then side panels, then the central content.
        self.top_bar(ctx);
        self.player_bar(ctx);
        self.status_bar(ctx);
        self.sidebar(ctx);
        self.content(ctx);

        if self.player.is_some() && !self.player.as_ref().is_some_and(Playback::is_paused) {
            ctx.request_repaint_after(Duration::from_millis(180));
        }
    }
}

fn tracks_for_queue(library: &[Track], search_results: &[Track], selected: &Track) -> Vec<Track> {
    if search_results.iter().any(|track| track.id == selected.id) {
        return search_results.to_vec();
    }
    if library.iter().any(|track| track.id == selected.id) {
        return library.to_vec();
    }
    vec![selected.clone()]
}

fn format_time(seconds: f32) -> String {
    let seconds = if seconds.is_finite() {
        seconds.max(0.0) as u64
    } else {
        0
    };
    format!("{}:{:02}", seconds / 60, seconds % 60)
}
