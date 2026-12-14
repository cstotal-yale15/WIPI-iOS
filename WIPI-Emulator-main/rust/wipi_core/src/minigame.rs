//! Local, opt-in comparison of guest data at user-marked minigame stages.
use std::{collections::BTreeMap, io::{BufWriter, Write}, path::Path};
use wie_backend::GuestMemory;
const MAX_BYTES: usize = 16 * 1024 * 1024;
const CHUNK: usize = 4096;
const MAX_ROWS: usize = 100_000;
#[derive(Default)]
pub struct Capture { previous: BTreeMap<u32, Vec<u8>>, stage: Option<u32> }
impl Capture {
    pub fn mark(&mut self, memory: &dyn GuestMemory, stage: u32, path: &Path) -> std::io::Result<()> {
        if stage > 3 { return Err(std::io::Error::other("invalid stage")); }
        if stage != 0 && self.stage.is_none() { return Err(std::io::Error::other("capture baseline first")); }
        let ranges = memory.data_ranges().map_err(|_| std::io::Error::other("data ranges unavailable"))?;
        let mut next = BTreeMap::new();
        let mut total = 0usize;
        let mut skipped = 0u64;
        for range in ranges {
            let mut address = range.start;
            while address < range.end {
                let length = ((range.end - address) as usize).min(CHUNK);
                if total + length > MAX_BYTES { skipped += u64::from(range.end - address); break; }
                let mut data = vec![0; length];
                if memory.read_bytes(address, &mut data).is_ok() {
                    total += length;
                    next.insert(address, data);
                } else { skipped += length as u64; }
                address += length as u32;
            }
        }
        if total == 0 { return Err(std::io::Error::other("no readable guest memory")); }
        let previous_stage = if stage == 0 { None } else { self.stage };
        let mut file = BufWriter::new(std::fs::File::create(path)?);
        writeln!(file, "# WIPI minigame capture v1; stage={stage}; previous={previous_stage:?}; captured_bytes={total}; skipped_bytes={skipped}")?;
        writeln!(file, "address,width,old_unsigned,new_unsigned")?;
        let mut changed = 0usize;
        let mut new_blocks = 0usize;
        if previous_stage.is_some() {
            for (&base, current) in &next {
                let Some(old) = self.previous.get(&base) else { new_blocks += 1; continue; };
                // Include full little-endian values, not only the changed byte, so candidate
                // counters and state variables can be recovered even with unchanged high bytes.
                for width in [4usize, 2, 1] {
                    for (index, (a, b)) in old.chunks_exact(width).zip(current.chunks_exact(width)).enumerate() {
                        let address = base + (index * width) as u32;
                        if address % width as u32 != 0 || a == b { continue; }
                        if changed < MAX_ROWS {
                            let mut before = [0u8; 4]; let mut after = [0u8; 4];
                            before[..width].copy_from_slice(a); after[..width].copy_from_slice(b);
                            writeln!(file, "0x{address:08x},{width},{},{}", u32::from_le_bytes(before), u32::from_le_bytes(after))?;
                        }
                        changed += 1;
                    }
                }
            }
        }
        writeln!(file, "# changed_rows={changed}; omitted_rows={}; new_blocks={new_blocks}; removed_blocks={}", changed.saturating_sub(MAX_ROWS), self.previous.keys().filter(|base| !next.contains_key(*base)).count())?;
        file.flush()?;
        self.previous = next;
        self.stage = Some(stage);
        tracing::debug!(target: "wipi_minigame", stage, ?previous_stage, total, skipped, changed, "USER_STAGE_CAPTURE");
        Ok(())
    }
}
