//! Local watchpoint exports and guarded, one-level guest pointer locators.
use std::{io::{BufWriter, Write}, ops::Range, path::Path};
use wie_backend::{GuestMemory, WatchReport, WatchSpec};

const HEAP_BASE: u32 = 0x4000_0000;
const MAX_SCAN: usize = 16 * 1024 * 1024;
const MAX_POINTERS: usize = 256;
const MAX_OFFSET: u32 = 4096;

fn contains(ranges: &[Range<u32>], address: u32, width: usize) -> bool {
    address.checked_add(width as u32).is_some_and(|end| ranges.iter().any(|r| r.start <= address && end <= r.end))
}
fn read(memory: &dyn GuestMemory, address: u32, width: usize) -> Option<u32> {
    if !matches!(width, 1 | 2 | 4) { return None; }
    let mut bytes = [0u8; 4];
    if memory.read_bytes(address, &mut bytes[..width]).ok()? != width { return None; }
    Some(u32::from_le_bytes(bytes))
}

/// Roots must be in the game's mapped static area; the resolved target must be in
/// current game data, not arbitrary runtime memory. This checks bounds, not semantics.
pub fn resolve(memory: &dyn GuestMemory, root: u32, offset: i32, width: usize) -> Option<(u32, u32)> {
    if root >= HEAP_BASE || root % 4 != 0 || !matches!(width, 1 | 2 | 4) { return None; }
    let ranges = memory.data_ranges().ok()?;
    if !contains(&ranges, root, 4) { return None; }
    let base = read(memory, root, 4)?;
    if base == 0 { return None; }
    let address = base.checked_add_signed(offset)?;
    if !contains(&ranges, address, width) { return None; }
    Some((address, read(memory, address, width)?))
}
pub fn guarded_write(memory: &mut dyn GuestMemory, root: u32, offset: i32, width: usize, expected_address: u32, expected: u32, replacement: u32) -> bool {
    let Some((address, value)) = resolve(memory, root, offset, width) else { return false; };
    if address != expected_address || value != expected || (width < 4 && replacement >= (1u32 << (width * 8))) { return false; }
    memory.write_bytes(address, &replacement.to_le_bytes()[..width]).is_ok()
}

#[derive(Default)]
pub struct Capture {
    pub report: Option<WatchReport>,
    initial: Option<u32>,
}
impl Capture {
    pub fn start(&mut self, memory: &mut dyn GuestMemory, spec: WatchSpec) -> bool {
        if !spec.valid() { return false; }
        let Some(initial) = read(memory, spec.address, spec.width as usize) else { return false; };
        if !memory.watch_start(spec) { return false; }
        self.report = None;
        self.initial = Some(initial);
        true
    }
    pub fn export(&mut self, memory: &mut dyn GuestMemory, path: &Path) -> std::io::Result<()> {
        if let Some(report) = memory.watch_stop() { self.report = Some(report); }
        let report = self.report.as_ref().ok_or_else(|| std::io::Error::other("no watchpoint"))?;
        let ranges = memory.data_ranges().unwrap_or_default();
        let (pointers, scanned, limited) = pointer_candidates(memory, &ranges, report.spec.address);
        let mut file = BufWriter::new(std::fs::File::create(path)?);
        let initial = self.initial.map_or_else(|| "null".to_owned(), |v| v.to_string());
        let final_value = read(memory, report.spec.address, report.spec.width as usize).map_or_else(|| "null".to_owned(), |v| v.to_string());
        writeln!(file, "{{\"schema\":1,\"address\":{},\"width\":{},\"initial\":{initial},\"final\":{final_value},\"reads\":{},\"writes\":{},", report.spec.address, report.spec.width, report.reads, report.writes)?;
        let recorded_reads = report.accesses.iter().filter(|a| !a.write).count() as u64;
        let recorded_writes = report.accesses.iter().filter(|a| a.write).count() as u64;
        writeln!(file, "\"omitted_reads\":{},\"omitted_writes\":{},\"pointer_scan_bytes\":{scanned},\"pointer_scan_limited\":{limited},", report.reads - recorded_reads, report.writes - recorded_writes)?;
        write!(file, "\"images\":[")?;
        for (i, r) in report.images.iter().enumerate() { write!(file, "{}{{\"base\":{},\"end\":{}}}", if i == 0 { "" } else { "," }, r.start, r.end)?; }
        writeln!(file, "],\"pointer_candidates\":[")?;
        for (i, &(root, base, offset)) in pointers.iter().enumerate() {
            write!(file, "{}{{\"root\":{root},\"base\":{base},\"offset\":{offset}}}", if i == 0 { "" } else { "," })?;
        }
        writeln!(file, "],\"accesses\":[")?;
        for (i, a) in report.accesses.iter().enumerate() {
            let image = report.images.iter().find(|r| r.contains(&a.pc));
            let image_base = image.map_or_else(|| "null".to_owned(), |r| r.start.to_string());
            let pc_offset = image.map_or_else(|| "null".to_owned(), |r| (a.pc - r.start).to_string());
            let opcode = a.instruction.map_or_else(|| "null".to_owned(), |v| v.to_string());
            write!(file, "{}{{\"instruction\":{opcode},\"instruction_width\":{},\"sequence\":{},\"pc\":{},\"image_base\":{image_base},\"pc_offset\":{pc_offset},\"cpsr\":{},\"registers\":{:?},\"address\":{},\"width\":{},\"write\":{},\"before\":{},\"after\":{}}}", if i == 0 { "" } else { ",\n" }, a.instruction_width, a.sequence, a.pc, a.cpsr, a.registers, a.address, a.width, a.write, a.before, a.after)?;
        }
        writeln!(file, "]}}")?;
        file.flush()
    }
}

// Static root candidates only. Positive offsets <= 4 KiB, in the same mapped
// data range as the target; never silently treats a candidate as a proven pointer.
fn pointer_candidates(memory: &dyn GuestMemory, ranges: &[Range<u32>], target: u32) -> (Vec<(u32,u32,u32)>, usize, bool) {
    let mut found = Vec::new();
    let mut scanned = 0;
    let mut limited = false;
    let Some(target_range) = ranges.iter().find(|r| r.contains(&target)) else { return (found, scanned, limited); };
    let mut buffer = vec![0u8; 65536];
    'outer: for range in ranges.iter().filter(|r| r.start < HEAP_BASE) {
        let Some(mut address) = range.start.checked_add(3).map(|v| v & !3) else { continue; };
        let end = range.end.min(HEAP_BASE);
        while address < end {
            let length = ((end - address) as usize).min(buffer.len()).min(MAX_SCAN - scanned) / 4 * 4;
            if length == 0 { limited |= scanned >= MAX_SCAN; if limited { break 'outer; } break; }
            scanned += length;
            if memory.read_bytes(address, &mut buffer[..length]).ok() == Some(length) {
                for (index, bytes) in buffer[..length].chunks_exact(4).enumerate() {
                    let base = u32::from_le_bytes(bytes.try_into().unwrap());
                    if base != 0 && target_range.contains(&base) && target.checked_sub(base).is_some_and(|delta| delta <= MAX_OFFSET) {
                        let root = address + (index * 4) as u32;
                        if found.len() == MAX_POINTERS { limited = true; break 'outer; }
                        found.push((root, base, target - base));
                    }
                }
            }
            address += length as u32;
        }
    }
    (found, scanned, limited)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wie_util::{ByteRead, ByteWrite, Result, WieError};
    struct Mem { bytes: Vec<u8>, report: Option<WatchReport> }
    impl ByteRead for Mem {
        fn read_bytes(&self, address: u32, result: &mut [u8]) -> Result<usize> {
            let start = address as usize;
            result.copy_from_slice(self.bytes.get(start..start + result.len()).ok_or(WieError::InvalidMemoryAccess(address))?);
            Ok(result.len())
        }
    }
    impl ByteWrite for Mem {
        fn write_bytes(&mut self, address: u32, data: &[u8]) -> Result<()> {
            let start = address as usize;
            self.bytes.get_mut(start..start + data.len()).ok_or(WieError::InvalidMemoryAccess(address))?.copy_from_slice(data);
            Ok(())
        }
    }
    impl GuestMemory for Mem {
        fn data_ranges(&self) -> Result<Vec<Range<u32>>> { Ok(vec![0x100..0x1000]) }
        fn watch_start(&mut self, spec: WatchSpec) -> bool { self.report = Some(WatchReport { spec, images: vec![], reads: 0, writes: 0, accesses: vec![] }); true }
        fn watch_stop(&mut self) -> Option<WatchReport> { self.report.take() }
    }
    #[test]
    fn pointer_relocates_and_guard_blocks_wrong_value() {
        let mut mem = Mem { bytes: vec![0; 0x1000], report: None };
        mem.write_bytes(0x100, &0x500u32.to_le_bytes()).unwrap();
        mem.write_bytes(0x510, &123u32.to_le_bytes()).unwrap();
        assert_eq!(resolve(&mem, 0x100, 16, 4), Some((0x510,123)));
        let (candidates, _, _) = pointer_candidates(&mem, &mem.data_ranges().unwrap(), 0x510);
        assert!(candidates.contains(&(0x100,0x500,16)));
        mem.write_bytes(0x100, &0x700u32.to_le_bytes()).unwrap();
        mem.write_bytes(0x710, &42u32.to_le_bytes()).unwrap();
        assert!(!guarded_write(&mut mem, 0x100, 16, 4, 0x510, 42, 999));
        assert!(!guarded_write(&mut mem, 0x100, 16, 4, 0x710, 123, 999));
        assert!(guarded_write(&mut mem, 0x100, 16, 4, 0x710, 42, 999));
        assert_eq!(resolve(&mem, 0x100, 16, 4), Some((0x710,999)));
        assert_eq!(read(&mem, 0x510, 4), Some(123));
    }
}
