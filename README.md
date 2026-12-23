# EvoDance — Loop Music for Windows

EvoDance v0.1 packages the current Rust desktop player in this repository as a Windows installer.

## Download

After the Windows build and packaging workflow succeeds, download **Loop-Music-Setup-v0.1.exe** from the [v0.1 Releases page](https://github.com/idealeo7/evodance/releases/tag/v0.1).

The installer is per-user and does not require administrator privileges. It installs the app, adds a Start Menu shortcut, offers an optional desktop shortcut, and registers an uninstaller.

## Features in this first release

- Local audio file picker and playlist
- Play/pause, previous/next, and volume
- Loop modes: Off, One, and All
- Dark desktop UI
- Windows x64 installer

This v0.1 is an early local music player, not a feature-identical rewrite of the Echo Music Android application. It does not include YouTube Music streaming, synchronized lyrics, offline streaming downloads, or cross-device sync.

## Build from source

Install the stable Rust toolchain and Visual Studio C++ Build Tools, then run:

```powershell
cargo test --all-targets
cargo build --release --target x86_64-pc-windows-msvc
```

The Windows setup is built with Inno Setup by `.github/workflows/build.yml`.

## License

No separate license file has been added yet. Confirm the intended project license before redistributing the source.
