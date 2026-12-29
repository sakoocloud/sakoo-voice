//! From the file of a browser to samples. ffmpeg runs as its own short-lived process, with one demuxer and no network.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::Failure;

/// A little more than the longest recording a client makes. The rest of a longer one is not read.
const MAX_SECONDS: &str = "150";
/// ffmpeg is killed after this many seconds: a crafted file must not hold a worker.
const DECODE_SECONDS: &str = "15";

/// A file and not a pipe: an MP4 may have its index at the end.
struct Scratch(PathBuf);

impl Scratch {
    fn write(file: &[u8]) -> std::io::Result<Scratch> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let scratch = Scratch(std::env::temp_dir().join(format!("recording-{}", NEXT.fetch_add(1, Ordering::Relaxed))));
        fs::write(&scratch.0, file)?;
        Ok(scratch)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// Mono samples at the rate of the recognizer.
pub fn decode(file: &[u8], demuxer: &str) -> Result<Vec<f32>, Failure> {
    let scratch = Scratch::write(file).map_err(|_| (500, "failed"))?;
    let output = Command::new("timeout")
        .args([DECODE_SECONDS, "ffmpeg", "-v", "quiet", "-nostdin", "-protocol_whitelist", "file", "-f", demuxer, "-i"])
        .arg(&scratch.0)
        .args(["-map", "0:a:0", "-t", MAX_SECONDS, "-ac", "1", "-ar", "16000", "-f", "f32le", "pipe:1"])
        .stdin(Stdio::null())
        .output()
        .map_err(|_| (500, "failed"))?;
    // A recording that was cut off still has its beginning, so what came out counts and not the exit code.
    let samples: Vec<f32> = output.stdout.as_chunks::<4>().0.iter().map(|sample| f32::from_le_bytes(*sample)).collect();
    if samples.is_empty() { Err((422, "undecodable")) } else { Ok(samples) }
}
