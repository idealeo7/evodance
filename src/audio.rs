use anyhow::{Context, Result};
use rodio::{Decoder, OutputStream, OutputStreamHandle, Sink, Source};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use std::time::Duration;

pub struct Playback {
    _stream: OutputStream,
    sink: Sink,
    duration: Option<Duration>,
}

impl Playback {
    pub fn open(path: &Path, volume: f32) -> Result<Self> {
        let file = File::open(path).with_context(|| format!("Cannot read {}", path.display()))?;
        let decoder = Decoder::new(BufReader::new(file))
            .context("This audio format could not be decoded.")?;
        let duration = decoder.total_duration();
        let (stream, stream_handle): (OutputStream, OutputStreamHandle) =
            OutputStream::try_default().context("No usable audio output device was found.")?;
        let sink =
            Sink::try_new(&stream_handle).context("Could not initialise the audio player.")?;
        sink.set_volume(volume.clamp(0.0, 1.0));
        sink.append(decoder);
        sink.play();
        Ok(Self {
            _stream: stream,
            sink,
            duration,
        })
    }

    pub fn toggle_pause(&self) {
        if self.sink.is_paused() {
            self.sink.play();
        } else {
            self.sink.pause();
        }
    }

    pub fn pause(&self) {
        self.sink.pause();
    }

    pub fn set_volume(&self, volume: f32) {
        self.sink.set_volume(volume.clamp(0.0, 1.0));
    }

    pub fn is_paused(&self) -> bool {
        self.sink.is_paused()
    }

    pub fn is_empty(&self) -> bool {
        self.sink.empty()
    }

    pub fn position(&self) -> Duration {
        self.sink.get_pos()
    }

    pub fn duration(&self) -> Option<Duration> {
        self.duration
    }

    pub fn seek(&self, position: Duration) -> Result<()> {
        self.sink
            .try_seek(position)
            .map_err(|_| anyhow::anyhow!("This audio stream does not support seeking."))
    }
}
