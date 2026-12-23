use eframe::egui;
use egui::{Color32, RichText, Vec2, Rounding, Stroke, Align, Layout};
use rodio::{Decoder, OutputStream, Sink};
use std::fs::File;
use std::io::BufReader;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Track {
    path: PathBuf,
    title: String,
}

struct LoopMusicApp {
    tracks: Vec<Track>,
    current_index: Option<usize>,
    is_playing: bool,
    loop_mode: LoopMode,
    volume: f32,
    position: f32,
    sink: Option<Arc<Mutex<Sink>>>,
    _stream: Option<OutputStream>,
}

#[derive(PartialEq, Clone, Copy)]
enum LoopMode {
    None,
    One,
    All,
}

impl Default for LoopMusicApp {
    fn default() -> Self {
        Self {
            tracks: Vec::new(),
            current_index: None,
            is_playing: false,
            loop_mode: LoopMode::All,
            volume: 0.75,
            position: 0.0,
            sink: None,
            _stream: None,
        }
    }
}

impl eframe::App for LoopMusicApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Release the sink lock before mutating playback state.
        let track_ended = self.is_playing
            && self
                .sink
                .as_ref()
                .and_then(|sink| sink.lock().ok().map(|guard| guard.empty()))
                .unwrap_or(false);
        if track_ended {
            self.on_track_ended();
        }

        // Modern dark theme
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(16, 16, 20);
        visuals.window_fill = Color32::from_rgb(24, 24, 30);
        visuals.extreme_bg_color = Color32::from_rgb(10, 10, 14);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(30, 30, 38);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(40, 40, 50);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(55, 55, 70);
        visuals.widgets.active.bg_fill = Color32::from_rgb(70, 110, 200);
        visuals.selection.bg_fill = Color32::from_rgb(70, 130, 255);
        visuals.selection.stroke = Stroke::new(1.0, Color32::from_rgb(100, 160, 255));
        ctx.set_visuals(visuals);

        egui::SidePanel::left("playlist")
            .resizable(true)
            .default_width(220.0)
            .show(ctx, |ui| {
                ui.add_space(12.0);
                ui.heading(RichText::new("Playlist").size(18.0).color(Color32::from_rgb(120, 180, 255)));
                ui.add_space(8.0);

                if ui.button(RichText::new("＋ Add Music").size(14.0)).clicked() {
                    self.open_files();
                }

                ui.add_space(8.0);
                ui.separator();

                let mut clicked_index = None;
                egui::ScrollArea::vertical().show(ui, |ui| {
                    for i in 0..self.tracks.len() {
                        let title = self.tracks[i].title.clone();
                        let is_current = self.current_index == Some(i);
                        let text = if is_current {
                            RichText::new(format!("▶ {title}"))
                                .strong()
                                .color(Color32::from_rgb(100, 180, 255))
                        } else {
                            RichText::new(title)
                        };

                        if ui.selectable_label(is_current, text).clicked() {
                            clicked_index = Some(i);
                        }
                    }
                });
                if let Some(index) = clicked_index {
                    self.current_index = Some(index);
                    self.play_current();
                }
            });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(16.0);
                ui.heading(RichText::new("Loop Music").size(36.0).color(Color32::from_rgb(90, 170, 255)));
                ui.label(RichText::new("Clean local player • Seamless looping").size(13.0).color(Color32::GRAY));
                ui.add_space(20.0);
            });

            // Album art / now playing area
            if let Some(idx) = self.current_index {
                if let Some(track) = self.tracks.get(idx) {
                    ui.vertical_centered(|ui| {
                        let art_size = 200.0;
                        let (rect, _) = ui.allocate_exact_size(Vec2::splat(art_size), egui::Sense::hover());
                        ui.painter().rect_filled(
                            rect,
                            Rounding::same(16.0),
                            Color32::from_rgb(30, 40, 70),
                        );
                        ui.painter().rect_stroke(
                            rect,
                            Rounding::same(16.0),
                            Stroke::new(2.0, Color32::from_rgb(70, 110, 180)),
                        );
                        ui.painter().text(
                            rect.center(),
                            egui::Align2::CENTER_CENTER,
                            "♪",
                            egui::FontId::proportional(80.0),
                            Color32::from_rgb(100, 180, 255),
                        );

                        ui.add_space(16.0);
                        ui.label(RichText::new(&track.title).size(22.0).strong());
                        ui.label(RichText::new("Local file").size(12.0).color(Color32::GRAY));
                    });
                }
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(80.0);
                    ui.label(RichText::new("No track selected").size(18.0).color(Color32::GRAY));
                    ui.label("Add music files to get started");
                });
            }

            ui.add_space(20.0);

            // Progress
            let progress = ui.add(
                egui::Slider::new(&mut self.position, 0.0..=1.0)
                    .show_value(false)
                    .trailing_fill(true),
            );
            if progress.drag_stopped() {
                // Simple seek placeholder — rodio doesn't support easy seeking
            }

            ui.add_space(12.0);

            // Playback controls
            ui.horizontal(|ui| {
                ui.with_layout(Layout::centered_and_justified(egui::Direction::LeftToRight), |ui| {
                    let btn_size = Vec2::new(52.0, 44.0);
                    if ui.add_sized(btn_size, egui::Button::new(RichText::new("⏮").size(18.0))).clicked() {
                        self.prev();
                    }
                    ui.add_space(8.0);

                    let play_icon = if self.is_playing { "⏸" } else { "▶" };
                    if ui.add_sized(Vec2::new(64.0, 52.0), egui::Button::new(RichText::new(play_icon).size(26.0))).clicked() {
                        self.toggle_play();
                    }
                    ui.add_space(8.0);

                    if ui.add_sized(btn_size, egui::Button::new(RichText::new("⏭").size(18.0))).clicked() {
                        self.next();
                    }
                });
            });

            ui.add_space(16.0);

            // Loop + volume
            ui.horizontal(|ui| {
                ui.label(RichText::new("Loop").size(13.0));
                ui.add_space(6.0);

                let modes = [
                    (LoopMode::None, "Off"),
                    (LoopMode::One, "One"),
                    (LoopMode::All, "All"),
                ];
                for (mode, label) in modes {
                    let selected = self.loop_mode == mode;
                    if ui.selectable_label(selected, label).clicked() {
                        self.loop_mode = mode;
                    }
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.add(egui::Slider::new(&mut self.volume, 0.0..=1.0).text("Volume"));
                    if let Some(sink) = &self.sink {
                        if let Ok(s) = sink.lock() {
                            s.set_volume(self.volume);
                        }
                    }
                });
            });

            ui.add_space(20.0);
            ui.separator();
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("Loop Music — Rust rewrite with improved UI").size(11.0).color(Color32::DARK_GRAY));
                ui.label(RichText::new("MP3 • FLAC • WAV • OGG • Local files").size(10.0).color(Color32::DARK_GRAY));
            });
        });

        if self.is_playing {
            ctx.request_repaint_after(Duration::from_millis(120));
        }
    }
}

impl LoopMusicApp {
    fn open_files(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Audio", &["mp3", "flac", "wav", "ogg", "m4a"])
            .set_title("Select music files")
            .pick_files()
        {
            for path in paths {
                let title = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Unknown")
                    .to_string();
                self.tracks.push(Track { path, title });
            }
            if self.current_index.is_none() && !self.tracks.is_empty() {
                self.current_index = Some(0);
            }
        }
    }

    fn play_current(&mut self) {
        let Some(path) = self
            .current_index
            .and_then(|idx| self.tracks.get(idx).map(|track| track.path.clone()))
        else {
            return;
        };

        self.stop();
        if let Ok((_stream, stream_handle)) = OutputStream::try_default() {
            if let Ok(sink) = Sink::try_new(&stream_handle) {
                sink.set_volume(self.volume);
                if let Ok(file) = File::open(&path) {
                    if let Ok(source) = Decoder::new(BufReader::new(file)) {
                        sink.append(source);
                        sink.play();
                        self.sink = Some(Arc::new(Mutex::new(sink)));
                        self._stream = Some(_stream);
                        self.is_playing = true;
                        self.position = 0.0;
                    }
                }
            }
        }
    }

    fn on_track_ended(&mut self) {
        match self.loop_mode {
            LoopMode::One => {
                self.play_current();
            }
            LoopMode::All => {
                self.next();
            }
            LoopMode::None => {
                self.is_playing = false;
                // Advance once, then stop if at end
                if let Some(idx) = self.current_index {
                    if idx + 1 < self.tracks.len() {
                        self.current_index = Some(idx + 1);
                        self.play_current();
                    }
                }
            }
        }
    }

    fn toggle_play(&mut self) {
        if let Some(sink) = &self.sink {
            if let Ok(s) = sink.lock() {
                if self.is_playing {
                    s.pause();
                    self.is_playing = false;
                } else {
                    s.play();
                    self.is_playing = true;
                }
            }
        } else if !self.tracks.is_empty() {
            if self.current_index.is_none() {
                self.current_index = Some(0);
            }
            self.play_current();
        }
    }

    fn stop(&mut self) {
        if let Some(sink) = &self.sink {
            if let Ok(s) = sink.lock() {
                s.stop();
            }
        }
        self.sink = None;
        self._stream = None;
        self.is_playing = false;
    }

    fn next(&mut self) {
        if let Some(idx) = self.current_index {
            let next = if idx + 1 < self.tracks.len() {
                idx + 1
            } else if self.loop_mode == LoopMode::All {
                0
            } else {
                return;
            };
            self.current_index = Some(next);
            self.play_current();
        }
    }

    fn prev(&mut self) {
        if let Some(idx) = self.current_index {
            let prev = if idx > 0 {
                idx - 1
            } else if self.loop_mode == LoopMode::All && !self.tracks.is_empty() {
                self.tracks.len() - 1
            } else {
                return;
            };
            self.current_index = Some(prev);
            self.play_current();
        }
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([780.0, 640.0])
            .with_min_inner_size([640.0, 520.0])
            .with_title("Loop Music"),
        ..Default::default()
    };

    eframe::run_native(
        "Loop Music",
        options,
        Box::new(|_cc| Ok(Box::new(LoopMusicApp::default()))),
    )
}
