#![no_std]
extern crate alloc;

use alloc::{format, string::String, vec::Vec};
use core::{
    any::Any,
    error::Error,
    fmt::{self, Display, Formatter},
    mem::{MaybeUninit, size_of},
    result,
    slice::from_raw_parts_mut,
};

use bytemuck::{AnyBitPattern, NoUninit, bytes_of};

#[derive(Debug)]
pub enum WieError {
    InvalidMemoryAccess(u32),
    AllocationFailure,
    JavaException(u32), // to pass java exception down to rust
    JavaExceptionUnwind { context_base: u32, target: u32, next_pc: u32 },
    Unimplemented(String),
    FatalError(String),
}

impl Display for WieError {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        match self {
            WieError::InvalidMemoryAccess(address) => write!(f, "Invalid memory access; address: {address}"),
            WieError::AllocationFailure => write!(f, "Allocation failure"),
            WieError::JavaException(exception) => write!(f, "Java exception: {exception:#x}"),
            WieError::JavaExceptionUnwind {
                context_base,
                target,
                next_pc,
            } => write!(
                f,
                "Java exception unwind: context_base={context_base:#x}, target={target:#x}, next_pc={next_pc:#x}"
            ),
            WieError::Unimplemented(message) => write!(f, "Unimplemented: {message}"),
            WieError::FatalError(message) => write!(f, "Fatal error: {message}"),
        }
    }
}

impl Error for WieError {}

pub type Result<T> = result::Result<T, WieError>;

pub trait ByteRead {
    fn read_bytes(&self, address: u32, result: &mut [u8]) -> Result<usize>;
}

pub trait ByteWrite {
    fn write_bytes(&mut self, address: u32, data: &[u8]) -> Result<()>;
}

pub fn read_generic<T, R>(reader: &R, address: u32) -> Result<T>
where
    T: Copy + AnyBitPattern + NoUninit,
    R: ?Sized + ByteRead,
{
    if address == 0 {
        return Err(WieError::InvalidMemoryAccess(address));
    }

    let mut destination = MaybeUninit::<T>::uninit();
    let destination_bytes = unsafe { from_raw_parts_mut(destination.as_mut_ptr().cast::<u8>(), size_of::<T>()) };
    let read = reader.read_bytes(address, destination_bytes)?;
    if read != destination_bytes.len() {
        return Err(WieError::FatalError(format!(
            "Short read at {address:#x}: expected {}, got {read}",
            destination_bytes.len()
        )));
    }

    Ok(unsafe { destination.assume_init() })
}

/// Reads a byte string excluding its first NUL. The starting address must be
/// nonzero; subsequent guest addresses wrap at 32 bits.
pub fn read_null_terminated_string_bytes<R>(reader: &R, address: u32) -> Result<Vec<u8>>
where
    R: ?Sized + ByteRead,
{
    if address == 0 {
        return Err(WieError::InvalidMemoryAccess(address));
    }

    let mut result = Vec::new();
    let mut cursor = address;
    let mut buffer = [0; 32];
    loop {
        let (size, read) = match reader.read_bytes(cursor, &mut buffer) {
            // The terminator may precede an unmapped byte in this chunk.
            Err(WieError::InvalidMemoryAccess(_)) => (1, reader.read_bytes(cursor, &mut buffer[..1])?),
            result => (buffer.len(), result?),
        };
        if read != size {
            return Err(WieError::FatalError(format!("Short read at {cursor:#x}: expected {size}, got {read}")));
        }

        let bytes = &buffer[..size];
        if let Some(end) = bytes.iter().position(|&byte| byte == 0) {
            result.extend_from_slice(&bytes[..end]);
            break;
        }

        // A string that outgrows one chunk is rarely longer than two: room for both saves regrowing it.
        if result.is_empty() {
            result.reserve(2 * size);
        }
        result.extend_from_slice(bytes);
        cursor = cursor.wrapping_add(size as u32);
    }

    Ok(result)
}

/// Whether the byte string at `address` is `expected` followed by a NUL. It is compared where it is,
/// a chunk at a time; a string that is shorter may end at the last mapped byte.
pub fn null_terminated_string_equals<R>(reader: &R, address: u32, expected: &[u8]) -> Result<bool>
where
    R: ?Sized + ByteRead,
{
    let mut buffer = [0; 32];
    let mut compared = 0;
    // The terminator is compared as the byte after the text.
    while compared <= expected.len() {
        let cursor = address.wrapping_add(compared as u32);
        let rest = &expected[compared..];
        let size = (rest.len() + 1).min(buffer.len());
        let (size, read) = match reader.read_bytes(cursor, &mut buffer[..size]) {
            Err(WieError::InvalidMemoryAccess(_)) => (1, reader.read_bytes(cursor, &mut buffer[..1])?),
            result => (size, result?),
        };
        if read != size {
            return Err(WieError::FatalError(format!("Short read at {cursor:#x}: expected {size}, got {read}")));
        }

        let (text, terminator) = buffer[..size].split_at(size.min(rest.len()));
        if text.iter().zip(rest).any(|(read, expected)| read != expected) || terminator.first().is_some_and(|&byte| byte != 0) {
            return Ok(false);
        }
        compared += size;
    }

    Ok(true)
}

pub fn write_null_terminated_string_bytes<W>(writer: &mut W, address: u32, bytes: &[u8]) -> Result<()>
where
    W: ?Sized + ByteWrite,
{
    if address == 0 {
        return Err(WieError::InvalidMemoryAccess(address));
    }

    // TODO temp
    writer.write_bytes(address, bytes)?;
    writer.write_bytes(address + bytes.len() as u32, &[0])?;

    Ok(())
}

pub fn write_generic<W, T>(writer: &mut W, address: u32, data: T) -> Result<()>
where
    W: ?Sized + ByteWrite,
    T: NoUninit,
{
    if address == 0 {
        return Err(WieError::InvalidMemoryAccess(address));
    }

    let data_slice = bytes_of(&data);

    writer.write_bytes(address, data_slice)
}

pub fn read_null_terminated_table<R>(reader: &R, base_address: u32) -> Result<Vec<u32>>
where
    R: ?Sized + ByteRead,
{
    if base_address == 0 {
        return Err(WieError::InvalidMemoryAccess(base_address));
    }

    let mut cursor = base_address;
    let mut result = Vec::new();
    loop {
        let item: u32 = read_generic(reader, cursor)?;
        if item == 0 {
            break;
        }
        result.push(item);

        cursor += 4;
    }

    Ok(result)
}

pub fn write_null_terminated_table<W>(writer: &mut W, base_address: u32, items: &[u32]) -> Result<()>
where
    W: ?Sized + ByteWrite,
{
    if base_address == 0 {
        return Err(WieError::InvalidMemoryAccess(base_address));
    }

    let mut cursor = base_address;
    for &item in items {
        write_generic(writer, cursor, item)?;

        cursor += 4;
    }
    write_generic(writer, cursor, 0u32)
}

pub trait AsAny {
    fn as_any(&self) -> &dyn Any;

    fn as_any_mut(&mut self) -> &mut dyn Any;
}

impl<T> AsAny for T
where
    T: Any,
{
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

#[cfg(test)]
mod tests {
    use alloc::vec;

    use super::*;

    struct StrictMemory {
        memory: Vec<u8>,
    }

    impl ByteRead for StrictMemory {
        fn read_bytes(&self, address: u32, result: &mut [u8]) -> Result<usize> {
            let address = address as usize;
            let end = address + result.len();
            if end > self.memory.len() {
                return Err(WieError::InvalidMemoryAccess(address as u32));
            }

            result.copy_from_slice(&self.memory[address..end]);

            Ok(result.len())
        }
    }

    #[test]
    fn terminated_string_reads_stop_at_the_reader_boundary() {
        for bytes in [b"".as_slice(), b"test", &[0xff, 0x80], &[b'x'; 31], &[b'x'; 32], &[b'x'; 33]] {
            let mut memory = StrictMemory { memory: vec![0] };
            memory.memory.extend_from_slice(bytes);
            memory.memory.push(0);
            assert_eq!(read_null_terminated_string_bytes(&memory, 1).unwrap(), bytes);
            assert!(null_terminated_string_equals(&memory, 1, bytes).unwrap());
            assert!(!null_terminated_string_equals(&memory, 1, &[bytes, b"x"].concat()).unwrap());
            assert!(bytes.is_empty() || !null_terminated_string_equals(&memory, 1, &bytes[1..]).unwrap());
            assert!(bytes.is_empty() || !null_terminated_string_equals(&memory, 1, &bytes[..bytes.len() - 1]).unwrap());
            memory.memory.pop();
            assert!(matches!(
                null_terminated_string_equals(&memory, 1, bytes),
                Err(WieError::InvalidMemoryAccess(address)) if address == bytes.len() as u32 + 1
            ));
            assert!(matches!(
                read_null_terminated_string_bytes(&memory, 1),
                Err(WieError::InvalidMemoryAccess(address)) if address == bytes.len() as u32 + 1
            ));
        }
    }
}
