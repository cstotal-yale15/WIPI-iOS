//! Opt-in rolling diagnostics, 4 MiB normally and 32 MiB after minigame trace starts.
use std::{collections::VecDeque, io::{self, Write}, path::Path, sync::{Mutex, OnceLock, atomic::{AtomicBool, Ordering}}};
use tracing_subscriber::{EnvFilter, Registry, reload};

const LIMIT: usize = 4 * 1024 * 1024;
const MINI_LIMIT: usize = 32 * 1024 * 1024;
const FILTER: &str = "info,wipi_graphics=debug,wie_wipi_c::api::graphics=debug";
static ENABLED: AtomicBool = AtomicBool::new(false);
static HANDLE: OnceLock<reload::Handle<EnvFilter, Registry>> = OnceLock::new();
static BUFFER: Mutex<LogBuffer> = Mutex::new(LogBuffer { limit: LIMIT, bytes: 0, dropped: 0, lines: VecDeque::new() });
struct LogBuffer { limit: usize, bytes: usize, dropped: usize, lines: VecDeque<Vec<u8>> }
impl LogBuffer {
    fn push(&mut self, line: Vec<u8>) {
        if line.len() > self.limit { self.dropped += 1; return; }
        while self.bytes + line.len() > self.limit {
            if let Some(old) = self.lines.pop_front() { self.bytes -= old.len(); self.dropped += 1; } else { break; }
        }
        self.bytes += line.len(); self.lines.push_back(line);
    }
}

pub fn init() {
    use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};
    let (filter, handle) = reload::Layer::new(EnvFilter::new("info"));
    if tracing_subscriber::registry().with(filter).with(tracing_subscriber::fmt::layer()
        .with_ansi(false).with_target(true).with_writer(|| Writer(Vec::new()))).try_init().is_ok() {
        let _ = HANDLE.set(handle);
    }
}
struct Writer(Vec<u8>);
impl Write for Writer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> { self.0.extend_from_slice(bytes); Ok(bytes.len()) }
    fn flush(&mut self) -> io::Result<()> { Ok(()) }
}
impl Drop for Writer {
    fn drop(&mut self) {
        if self.0.is_empty() { return; }
        if ENABLED.load(Ordering::Relaxed) {
            if let Ok(mut buf) = BUFFER.lock() { buf.push(std::mem::take(&mut self.0)); }
        } else { let _ = io::stderr().write_all(&self.0); }
    }
}
pub fn set_enabled(enabled: bool) -> bool {
    let Some(handle) = HANDLE.get() else { return false; };
    if enabled == ENABLED.load(Ordering::Relaxed) { return true; }
    if enabled {
        if let Ok(mut buf) = BUFFER.lock() { *buf = LogBuffer { limit: LIMIT, bytes: 0, dropped: 0, lines: VecDeque::new() }; } else { return false; }
        ENABLED.store(true, Ordering::Relaxed);
        if handle.reload(EnvFilter::new(FILTER)).is_err() { ENABLED.store(false, Ordering::Relaxed); return false; }
        tracing::info!(target: "wipi_graphics", "ROUND03 graphics capture started");
    } else {
        tracing::info!(target: "wipi_graphics", "graphics capture stopped");
        if handle.reload(EnvFilter::new("info")).is_err() { return false; }
        ENABLED.store(false, Ordering::Relaxed);
    }
    true
}
pub fn minigame_trace(enabled: bool) -> bool {
    let Some(handle) = HANDLE.get() else { return false; };
    if enabled && !set_enabled(true) { return false; }
    let filter = if enabled { format!("{FILTER},wipi_minigame=debug") }
        else if ENABLED.load(Ordering::Relaxed) { FILTER.to_owned() } else { "info".to_owned() };
    if handle.reload(EnvFilter::new(filter)).is_err() { return false; }
    if enabled {
        if let Ok(mut buf) = BUFFER.lock() { buf.limit = MINI_LIMIT; }
        tracing::info!(target: "wipi_minigame", "MINIGAME_TRACE_START");
    } else { tracing::info!(target: "wipi_minigame", "MINIGAME_TRACE_STOP"); }
    true
}
pub fn mark() { tracing::debug!(target: "wipi_graphics", "USER_MARK: visible corruption"); }
pub fn export(path: &Path) -> io::Result<()> {
    let (dropped, lines) = {
        let buf = BUFFER.lock().map_err(|_| io::Error::other("log lock poisoned"))?;
        (buf.dropped, buf.lines.clone())
    };
    let mut file = std::io::BufWriter::new(std::fs::File::create(path)?);
    writeln!(file, "WIPI ROUND03 graphics log | dropped oldest records: {dropped} | records: {}", lines.len())?;
    for line in lines { file.write_all(&line)?; }
    file.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn log_is_bounded_and_preserves_whole_records() {
        let mut b = LogBuffer { limit: LIMIT, bytes: 0, dropped: 0, lines: VecDeque::new() };
        b.push(vec![1; LIMIT]); b.push(vec![2; 5]);
        assert_eq!(b.bytes, 5); assert_eq!(b.dropped, 1);
        assert_eq!(b.lines.front().unwrap(), &vec![2; 5]);
    }
}
