# Loop Music

A clean, modern local music player written in Rust.

Inspired by the playback and looping ideas from Echo Music, rewritten as a lightweight desktop app with a better UI focused on seamless looping.

## Features

- Play local audio files (MP3, FLAC, WAV, OGG)
- Loop modes: Off / Repeat One / Repeat All
- Playlist sidebar (click to play)
- Dark modern UI with rounded elements
- Volume control
- Simple, responsive layout

## Get the Windows .exe

The Windows executable is built automatically via GitHub Actions.

1. Go to the **Actions** tab of this repository.
2. Open the latest **Build Windows EXE** workflow run.
3. Download the **loop-music-windows** artifact.
4. Extract and run `loop_music.exe`.

You can also trigger a new build manually from the Actions tab (workflow_dispatch).

## Build from source

```bash
cargo run --release
```

## Notes

This is a focused local player. It does not include YouTube Music streaming, lyrics, or the full feature set of the original Android Echo Music app. The goal was a Rust rewrite with improved UI and reliable loop playback.

Built with:
- egui / eframe (UI)
- rodio (audio)
- rfd (file dialog)
