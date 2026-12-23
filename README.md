# Echo Music — Windows Rust Port (first implementation slice)

This directory is the **Windows-focused Rust implementation project** based on the publicly documented feature set of [EchoMusicApp/Echo-Music v1.4.12](https://github.com/EchoMusicApp/Echo-Music/tree/v1.4.12). It is not an official release and is not yet feature-identical to the Android application. The remaining port work is tracked in [`PORTING_STATUS.md`](PORTING_STATUS.md).

## Implemented in this slice

- Native Windows-oriented desktop UI using `eframe`/`egui`.
- Scan a selected folder and build a local audio library with file tags when available.
- Local playback, pause/resume, previous/next, volume, and seeking using `rodio`.
- Local search across title, artist, and album.
- Persist library paths, settings, and locally-created playlists in the user's app-data folder.
- Online search through `yt-dlp`, with background audio extraction/download and local playback after download.
- LRCLIB lyric lookup and LRC timestamp parsing/highlighting.
- Windows build instructions and unit tests for core parsing/search helpers.

## Requirements

1. For source builds, install the stable Rust toolchain with the **x86_64-pc-windows-msvc** target and Visual Studio C++ Build Tools.
2. For source builds, install [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) and [FFmpeg](https://ffmpeg.org/) and add them to `PATH` for online search/downloads.
3. The v0.1 Windows installer bundles `yt-dlp.exe`, `ffmpeg.exe`, and `ffprobe.exe`, so online search and audio extraction do not require a separate PATH setup. Local playback supports the formats compiled into `rodio` and its enabled decoders.

## Build on Windows

Open PowerShell in this directory:

```powershell
rustup update stable
rustup target add x86_64-pc-windows-msvc
cargo test
cargo run --release
```

For a release executable:

```powershell
cargo build --release --target x86_64-pc-windows-msvc
```

The executable will be under `target\x86_64-pc-windows-msvc\release\echo-music-windows.exe`. The GitHub Actions workflow packages the executable and bundled media tools into a per-user Windows installer (`Echo-Music-Setup-v0.1.exe`) using Inno Setup.

## Data location

The app uses the Windows local application-data folder resolved by the `directories` crate. It stores `library.json` and downloaded audio in a `downloads` subfolder. The library database records file paths; it does not copy your existing local music collection.

## Important parity note

The Android `v1.4.12` repository is a large Kotlin/Jetpack Compose application with separate modules for YouTube Music extraction, playback, lyrics providers, DSP, cloud integrations, recognition, recommendations, podcasts, Spotify, and cross-device features. A true Rust rewrite needs each of those systems to be implemented and tested rather than replaced with placeholder buttons. This first slice intentionally documents the work still required instead of claiming that every original feature already works. See [`PORTING_STATUS.md`](PORTING_STATUS.md).

## License and attribution

The upstream Echo Music project identifies itself as GPL-3.0. This independent porting project is intended to remain GPL-compatible; see the upstream [`LICENSE`](https://github.com/EchoMusicApp/Echo-Music/blob/v1.4.12/LICENSE) and preserve license notices in any redistributed derivative. It is not affiliated with YouTube, YouTube Music, or Google. Use online functionality in accordance with applicable service terms and copyright law.
