//! Opt-in, local-only point-in-time guest memory capture. No game data is bundled.
//! v2 stores bytes once per snapshot, not truncated 1/2/4-byte CSV differences.
use std::{io::{self, BufWriter, Write}, ops::Range, path::Path, time::{SystemTime, UNIX_EPOCH}};
use wie_backend::GuestMemory;

const CHUNK: usize = 4096;
// ZIP exporter supports 128 MiB per file. Leave margin for headers and compression.
// An oversized capture is refused as a whole, never silently truncated.
const MAX_FILE: u64 = 96 * 1024 * 1024;
const UNKNOWN_MODE: u32 = u32::MAX;

#[derive(Default)]
pub struct Capture { run: Option<u64>, sequence: u32 }

fn word(memory: &dyn GuestMemory, address: u32) -> Option<u32> {
    let mut b = [0; 4];
    (memory.read_bytes(address, &mut b).ok()? == 4).then_some(u32::from_le_bytes(b))
}

fn put32(out: &mut impl Write, value: u32) -> io::Result<()> { out.write_all(&value.to_le_bytes()) }
fn put64(out: &mut impl Write, value: u64) -> io::Result<()> { out.write_all(&value.to_le_bytes()) }

fn layout(ranges: &mut Vec<Range<u32>>) -> io::Result<u64> {
    ranges.retain(|r| r.start < r.end);
    ranges.sort_unstable_by_key(|r| r.start);
    if ranges.windows(2).any(|r| r[0].end > r[1].start) {
        return Err(io::Error::other("overlapping guest ranges"));
    }
    let mut size = 32u64 + 24; // header + footer
    let mut total = 0u64;
    for r in ranges.iter() {
        let n = u64::from(r.end - r.start);
        total += n;
        size += 8 + n + n.div_ceil(CHUNK as u64) * 4;
        if size > MAX_FILE { return Err(io::Error::other("snapshot exceeds 96 MiB safety limit")); }
    }
    if total == 0 { return Err(io::Error::other("no guest data ranges")); }
    Ok(total)
}

// Separate serializer permits tests with a synthetic address space. A short read
// keeps the readable prefix and marks the remainder unknown, never zero-filled.
fn write_snapshot(out: &mut impl Write, ranges: &[Range<u32>], run: u64, seq: u32,
                  stage: u32, mode: u32, total: u64,
                  mut read: impl FnMut(u32, &mut [u8]) -> usize) -> io::Result<u64> {
    out.write_all(b"WIPIMEM2")?;
    put64(out, run)?;
    for n in [seq, stage, mode, ranges.len() as u32] { put32(out, n)?; }
    let mut captured = 0u64;
    let mut buffer = [0u8; CHUNK];
    for r in ranges {
        put32(out, r.start)?;
        put32(out, r.end - r.start)?;
        let mut address = r.start;
        while address < r.end {
            let n = ((r.end - address) as usize).min(CHUNK);
            let got = read(address, &mut buffer[..n]).min(n);
            put32(out, got as u32)?;
            out.write_all(&buffer[..got])?;
            captured += got as u64;
            address += n as u32;
        }
    }
    if captured == 0 { return Err(io::Error::other("no readable guest memory")); }
    out.write_all(b"WIPIEND2")?;
    put64(out, total)?;
    put64(out, captured)?;
    Ok(captured)
}

impl Capture {
    pub fn mark(&mut self, memory: &dyn GuestMemory, stage: u32, path: &Path) -> io::Result<()> {
        if stage > 3 { return Err(io::Error::other("invalid stage")); }
        let (run, seq) = if stage == 0 {
            let run = SystemTime::now().duration_since(UNIX_EPOCH)
                .map_err(|_| io::Error::other("invalid clock"))?.as_nanos() as u64;
            (run, 0)
        } else {
            (self.run.ok_or_else(|| io::Error::other("capture baseline first"))?,
             self.sequence.checked_add(1).ok_or_else(|| io::Error::other("capture sequence overflow"))?)
        };
        let mut ranges = memory.data_ranges().map_err(|_| io::Error::other("data ranges unavailable"))?;
        let total = layout(&mut ranges)?;
        // Raw dispatcher value, not an inferred minigame name. Only record after
        // validating the known root and target are both in captured ranges.
        let contains = |a: u32| ranges.iter().any(|r| r.start <= a && a + 4 <= r.end);
        let mode = if contains(0x17654c) && contains(0x17dfc0) && word(memory, 0x17654c) == Some(0x17dfc0) {
            word(memory, 0x17dfc0).unwrap_or(UNKNOWN_MODE)
        } else { UNKNOWN_MODE };
        let mut file = BufWriter::new(std::fs::File::create(path)?);
        let captured = write_snapshot(&mut file, &ranges, run, seq, stage, mode, total,
            |address, bytes| memory.read_bytes(address, bytes).unwrap_or(0))?;
        file.flush()?;
        file.get_ref().sync_all()?;
        self.run = Some(run);
        self.sequence = seq;
        tracing::debug!(target: "wipi_minigame", stage, seq, run, mode, total, captured, "USER_SNAPSHOT_V2");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stores_unchanged_and_new_bytes_without_row_limit() {
        let mut ranges = vec![0x4000..0x4003, 0x1000..0x41000];
        // Separate ranges and a payload larger than the old 100k row limit.
        ranges[0] = 0x50000..0x50003;
        let total = layout(&mut ranges).unwrap();
        let mut out = Vec::new();
        let count = write_snapshot(&mut out, &ranges, 9, 0, 0, 1, total, |a, b| {
            b.fill(if a >= 0x50000 { 42 } else { 7 }); b.len()
        }).unwrap();
        assert_eq!(count, total);
        assert_eq!(&out[..8], b"WIPIMEM2");
        assert_eq!(&out[out.len()-24..out.len()-16], b"WIPIEND2");
        assert_eq!(&out[out.len()-27..out.len()-24], &[42,42,42]);
    }
    #[test]
    fn partial_read_not_zero_filled() {
        let mut ranges = vec![0x1000..0x1008];
        let total = layout(&mut ranges).unwrap();
        let mut out = Vec::new();
        assert_eq!(write_snapshot(&mut out, &ranges, 1, 1, 1, 1, total, |_, b| {
            b[..3].copy_from_slice(&[1,2,3]); 3
        }).unwrap(), 3);
        assert_eq!(&out[40..44], &3u32.to_le_bytes());
        assert_eq!(&out[44..47], &[1,2,3]);
        assert_eq!(out.len(), 71);
    }
    #[test]
    fn refuses_oversize_and_overlap() {
        assert!(layout(&mut vec![0..(MAX_FILE as u32)]).is_err());
        assert!(layout(&mut vec![1..5, 4..6]).is_err());
    }
}
