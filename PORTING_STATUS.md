# Android v1.4.12 → Windows Rust feature-parity checklist

This checklist prevents the initial Windows port from being mistaken for a complete replacement. `Implemented` means code exists in this first slice; `Partial` means only a base is present; `Not ported` means feature parity is still required. No Android feature is intentionally being declared removed.

## Implemented in this slice

- [x] Local music-folder scan and common audio file discovery.
- [x] File-tag reading where the selected file exposes tags.
- [x] Local playback, pause/resume, previous/next, volume, and seek.
- [x] Local library search and basic queue.
- [x] Basic playlist creation and membership persistence.
- [x] Online search and audio extraction through an external `yt-dlp` installation.
- [x] Local download cache.
- [x] LRCLIB lyric lookup, LRC parsing, and current-line highlight.
- [x] Basic dark desktop layout and saved volume preference.

## Still required for full parity

### YouTube Music, discovery, and streaming

- [ ] Port the complete InnerTube client, API models, client-context handling, continuation paging, browse/search feeds, charts, moods, genres, and regional discovery.
- [ ] Port YouTube player config parsing, JavaScript cipher/SABR solving, PO-token handling, renderer recovery, and resilient stream selection; do not rely on `yt-dlp` as a substitute for all upstream logic.
- [ ] Streaming quality selection, video/audio mode switch, 320-kbps extension routing, lossless/hi-res extension routing, format/bitrate indicators, data-saver behavior, and retry/fallback rules.
- [ ] Full online album, artist, playlist, and music-video screens and queue manipulation.

### Player, audio, and downloads

- [ ] Crossfade, gapless transition checks, pause-on-mute, Bluetooth/headphone resume, background/session controls, output-device selection, bit-perfect USB audio, DSP/equalizer, loudness normalisation, spatial reverb, stereo widening, automix ducking, and audio export.
- [ ] Full download manager with progress, pause/resume, retries, cache eviction, export, and download queue.
- [ ] Ringtone conversion/trimming and local song editor/cover-art workflows.
- [ ] Complete local metadata and album-art pipeline; expanded format tests and regression tests.

### Lyrics and music information

- [ ] Port every original lyrics provider and the provider-priority configuration: Lyrics+, Kugou, LRCLIB, BetterLyrics, SimpMusic, YoulyPlus, Paxsenix, Unison, and related providers.
- [ ] All original lyrics layouts/animations, word-by-word timing, translation-provider settings, lyrics editing, lyric image cards, and song-DNA annotations.
- [ ] Wikipedia/Genius metadata and fallback logic.

### Recommendations, AI, and recognition

- [ ] Music DNA, Echo Brain/local taste engine, AI playlist generation/modification, smart recommendations, listening-momentum ranking, and recommendation workers.
- [ ] Weather-aware recommendations and location integration.
- [ ] Echo Find recognition pipeline, Shazam-signature generation, recognition history, and microphone/device capture.
- [ ] Listening analytics, wrapped/year-in-review views, scrobbling/outbox, Last.fm and ListenBrainz connections.

### Accounts and service integrations

- [ ] Google/YouTube account authentication and session handling.
- [ ] Spotify sign-in, playlist import, recommendation sources, mapping, and playback resolution.
- [ ] Discord OAuth, Rich Presence, asset registration, and gateway client.
- [ ] Jellyfin and Navidrome cloud-library connections.
- [ ] Extension manager and custom audio/lyrics extension servers.
- [ ] Odesli sharing and cross-platform links.

### Cross-device, podcasts, and platform features

- [ ] Echo Connect: local discovery, six-digit pairing, account handoff, bidirectional playlists, Spotify playlist sync, podcast progress sync, remote transport/volume/seek, and scheduled sync.
- [ ] Listen Together protocol and LAN sync.
- [ ] Podcast discovery, video/episode playback, progress persistence, and episode notifications.
- [ ] Google Cast / media-router behavior where supported by a Windows equivalent.
- [ ] System tray, media keys, OS media session, global shortcuts, notifications, background mode, and accessibility equivalents.

### UX, preferences, quality, and release engineering

- [ ] Recreate the rest of the Material You/Apple-inspired player variants, dynamic artwork palettes, transitions, glass/backdrop effects, dense/sparse layouts, icon/font selection, custom icon editor, and app theming settings.
- [ ] Port every Android settings page, privacy/export/backup/restore, logs, update/changelog/about screens, and all persisted preference keys.
- [ ] Complete automated integration tests, audio device tests, Windows CI build, release packaging/installer, crash reporting opt-in policy, and migration tests.

## Verification statement

No Windows compile or runtime test was executed when this archive was prepared because the current build environment does not have `rustc`/`cargo` installed and could not download toolchains. The project contains unit tests (`cargo test`) and build instructions, but those tests must be run in a Rust-enabled Windows environment before calling the port verified or bug-free.
