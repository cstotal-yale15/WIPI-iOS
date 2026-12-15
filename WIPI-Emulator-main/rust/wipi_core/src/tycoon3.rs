//! Game-specific RAM locators for the SHA-gated iOS cheat menu. No game code or assets.
use std::ops::Range;
use wie_backend::GuestMemory;

pub const COUNT: usize = 98;
const MONEY_ROOT: u32 = 0x00176b40;
const MONEY: u32 = 0x0017a6e0;
const ARRAY_ROOTS: [u32; 5] = [0x001768f0, 0x001768f4, 0x001768f8, 0x001768fc, 0x00176900];
const ARRAY_SLOTS: u32 = 0x0017527c;
const TABLE_ROOT: u32 = 0x0017762c;
const FLAGS_ROOT: u32 = 0x00177630;
const SIZES_ROOT: u32 = 0x00177634;
const ARRAY_BYTES: u32 = (COUNT * 2) as u32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot { pub address: u32, pub values: Vec<u32> }

pub fn count(field: u32) -> Option<usize> { match field { 0..=2 => Some(1), 3..=5 => Some(COUNT), _ => None } }
fn maximum(field: u32) -> u32 { match field { 3 | 4 => 32767, 5 => 32767, _ => 65535 } }
fn contains(ranges: &[Range<u32>], address: u32, size: usize) -> bool {
    address.checked_add(size as u32).is_some_and(|end| ranges.iter().any(|r| r.start <= address && end <= r.end))
}
fn bytes(memory: &dyn GuestMemory, ranges: &[Range<u32>], address: u32, out: &mut [u8]) -> Option<()> {
    if !contains(ranges, address, out.len()) || memory.read_bytes(address, out).ok()? != out.len() { return None; }
    Some(())
}
fn word(memory: &dyn GuestMemory, ranges: &[Range<u32>], address: u32) -> Option<u32> {
    if address % 4 != 0 { return None; }
    let mut b = [0; 4]; bytes(memory, ranges, address, &mut b)?; Some(u32::from_le_bytes(b))
}
fn root(memory: &dyn GuestMemory, ranges: &[Range<u32>], root: u32, expected: u32) -> Option<u32> {
    (word(memory, ranges, root)? == expected).then_some(expected)
}
fn resolve(memory: &dyn GuestMemory, ranges: &[Range<u32>], field: u32) -> Option<u32> {
    root(memory, ranges, MONEY_ROOT, MONEY)?;
    match field {
        // The game performs 64-bit money arithmetic. Preserve the high word; refuse
        // rather than truncate a balance that is outside the supported low-word mode.
        0 => (word(memory, ranges, MONEY + 4)? == 0).then_some(MONEY),
        1 => root(memory, ranges, 0x0017667c, 0x0017d720), // fame
        2 => root(memory, ranges, 0x001767b4, 0x0017d580), // trust
        3..=5 => {
            let table = root(memory, ranges, TABLE_ROOT, 0x0017eb20)?;
            let flags = root(memory, ranges, FLAGS_ROOT, 0x0017e308)?;
            // This root identifies a table, not an indirect pointer to a table.
            // Its first word can be zero. Validate the actual allocation's size
            // header instead; no speculative dereference or fixed heap address.
            root(memory, ranges, SIZES_ROOT, 0x00180b20)?;
            let mut arrays = [0u32; 5];
            for (i, r) in ARRAY_ROOTS.iter().enumerate() {
                let slot = root(memory, ranges, *r, ARRAY_SLOTS + 4 * i as u32)?;
                let handle = word(memory, ranges, slot)?;
                if !(1..=2047).contains(&handle) { return None; }
                let mut active = [0];
                bytes(memory, ranges, flags.checked_add(handle)?, &mut active)?;
                if active[0] != 1 { return None; }
                let entry = word(memory, ranges, table.checked_add(handle * 4)?)?;
                if entry < 0x4000_0000 { return None; }
                let block = word(memory, ranges, entry)?;
                // The handle entry points to its adjacent allocation header.
                // Validate the observed allocator layout before reading the payload.
                if block != entry.checked_add(4)? || word(memory, ranges, block)? != ARRAY_BYTES { return None; }
                let address = block.checked_add(8)?;
                // Require the entire header and payload to be mapped guest heap.
                if address % 2 != 0 || !contains(ranges, entry, 12 + ARRAY_BYTES as usize) { return None; }
                if arrays[..i].iter().any(|&a| a.abs_diff(address) < ARRAY_BYTES + 12) { return None; }
                arrays[i] = address;
            }
            Some(arrays[match field { 3 => 0, 4 => 1, _ => 4 }])
        }
        _ => None,
    }
}
fn snapshot(memory: &dyn GuestMemory, ranges: &[Range<u32>], field: u32) -> Option<Snapshot> {
    let address = resolve(memory, ranges, field)?;
    let n = count(field)?;
    let values = if n == 1 { vec![word(memory, ranges, address)?] } else {
        let mut b = [0u8; COUNT * 2]; bytes(memory, ranges, address, &mut b)?;
        b.chunks_exact(2).map(|v| u16::from_le_bytes([v[0], v[1]]) as u32).collect()
    };
    Some(Snapshot { address, values })
}
pub fn read(memory: &dyn GuestMemory, field: u32) -> Option<Snapshot> {
    snapshot(memory, &memory.data_ranges().ok()?, field)
}
/// Read, resolve again, compare the entire original snapshot, and write in a single
/// emulator-thread job. A whole-array update is one contiguous memory write.
/// 0=refused; 1=verified; 2=write failed but original verified; 3=restore not verified.
pub fn apply(memory: &mut dyn GuestMemory, field: u32, index: i32, expected: Snapshot, replacement: u32) -> u32 {
    let Some(n) = count(field) else { return 0; };
    if replacement > maximum(field) || expected.values.len() != n || index < -1 || index >= n as i32 { return 0; }
    let Ok(ranges) = memory.data_ranges() else { return 0; };
    if snapshot(memory, &ranges, field).as_ref() != Some(&expected) { return 0; }
    let mut changed = expected.clone();
    if index == -1 { changed.values.fill(replacement); } else { changed.values[index as usize] = replacement; }
    let encode = |values: &[u32]| -> Vec<u8> {
        if n == 1 { values[0].to_le_bytes().to_vec() }
        else { values.iter().flat_map(|v| (*v as u16).to_le_bytes()).collect() }
    };
    if memory.write_bytes(changed.address, &encode(&changed.values)).is_ok() && snapshot(memory, &ranges, field).as_ref() == Some(&changed) { return 1; }
    let _ = memory.write_bytes(expected.address, &encode(&expected.values));
    if snapshot(memory, &ranges, field).as_ref() == Some(&expected) { 2 } else { 3 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;
    use wie_util::{ByteRead, ByteWrite, Result};
    #[derive(Default)]
    struct Mock { data: BTreeMap<u32, u8>, writes: usize }
    impl ByteRead for Mock {
        fn read_bytes(&self, address: u32, out: &mut [u8]) -> Result<usize> {
            for (i, byte) in out.iter_mut().enumerate() { *byte = *self.data.get(&(address + i as u32)).unwrap_or(&0); }
            Ok(out.len())
        }
    }
    impl ByteWrite for Mock {
        fn write_bytes(&mut self, address: u32, data: &[u8]) -> Result<()> {
            self.writes += 1;
            for (i, byte) in data.iter().enumerate() { self.data.insert(address + i as u32, *byte); }
            Ok(())
        }
    }
    impl GuestMemory for Mock {
        fn data_ranges(&self) -> Result<Vec<Range<u32>>> { Ok(vec![0x100000..0x190000, 0x40000000..0x40010000]) }
    }
    impl Mock {
        fn put(&mut self, address: u32, value: u32) { self.write_bytes(address, &value.to_le_bytes()).unwrap(); }
        fn fixture() -> Self {
            let mut m = Self::default();
            for (r, a) in [(MONEY_ROOT,MONEY),(0x17667c,0x17d720),(0x1767b4,0x17d580),(TABLE_ROOT,0x17eb20),(FLAGS_ROOT,0x17e308),(SIZES_ROOT,0x180b20),(0x180b20,0)] { m.put(r,a); }
            m.put(MONEY,1235); m.put(0x17d720,302); m.put(0x17d580,305);
            for (i, r) in ARRAY_ROOTS.iter().enumerate() {
                let handle = i as u32 + 325;
                let slot = ARRAY_SLOTS + i as u32 * 4;
                let entry = 0x40004000 + i as u32 * 0x400;
                m.put(*r,slot); m.put(slot,handle);
                m.write_bytes(0x17e308+handle,&[1]).unwrap();
                m.put(0x17eb20+handle*4,entry); m.put(entry,entry+4);
                m.put(entry+4, ARRAY_BYTES);
                m.write_bytes(entry+12,&[0;196]).unwrap();
            }
            m.writes=0; m
        }
    }
    #[test]
    fn mapping_and_guarded_edits() {
        let mut m=Mock::fixture();
        assert_eq!(read(&m,0).unwrap().values,vec![1235]);
        assert_eq!(read(&m,1).unwrap().values,vec![302]);
        assert_eq!(read(&m,2).unwrap().values,vec![305]);
        let first=read(&m,3).unwrap();
        assert_eq!(first.address,0x4000400c);
        assert_eq!(apply(&mut m,3,10,first.clone(),80),1);
        assert_eq!(m.writes,1);
        let updated=read(&m,3).unwrap();
        assert_eq!(updated.values[10],80); assert_eq!(updated.values[11],0);
        assert_eq!(apply(&mut m,3,-1,first,90),0);
        assert_eq!(apply(&mut m,3,-1,updated,90),1);
        assert_eq!(read(&m,3).unwrap().values,vec![90;98]);
        assert_eq!(read(&m,4).unwrap().values,vec![0;98]);
        assert_eq!(read(&m,5).unwrap().values,vec![0;98]);
        m.put(0x40004004,194);
        assert!(read(&m,3).is_none());
        m.put(0x40004004, ARRAY_BYTES);
        m.write_bytes(0x17e308+325,&[0]).unwrap();
        assert!(read(&m,3).is_none());
        m.write_bytes(0x17e308+325,&[1]).unwrap();
        m.put(0x17eb20+326*4,0x40004000); // overlapping allocations
        assert!(read(&m,3).is_none());
        m.put(MONEY+4,1); assert!(read(&m,0).is_none());
    }
}
