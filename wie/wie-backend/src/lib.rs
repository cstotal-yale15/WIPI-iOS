#![no_std]
extern crate alloc;

mod audio_sink;
pub mod canvas;
mod database;
mod executor;
mod platform;
pub mod offline_probe;
mod screen;
mod storage_request;
mod system;
mod task;
mod task_runner;
pub mod text_layout;
mod time;

pub use self::{
    audio_sink::{AudioCommand, AudioEventData, AudioHandle, AudioSequence, AudioSink, TimedAudioEvent},
    canvas::Font,
    database::{Database, DatabaseRepository, RecordId},
    executor::{AsyncCallable, AsyncCallableResult},
    platform::{Filesystem, Platform},
    screen::Screen,
    storage_request::StorageRequest,
    system::{Event, FilesystemOverlay, KeyCode, System, normalize_guest_path},
    task::YieldFuture,
    task_runner::{DefaultTaskRunner, TaskRunner},
    time::Instant,
};

use alloc::{boxed::Box, collections::BTreeMap, format, string::String, vec::Vec};
use core::ops::Range;

use wie_core_arm_aot::CompiledExecutor;
use wie_util::{ByteRead, ByteWrite, Result, WieError};

pub trait Emulator {
    fn handle_event(&mut self, event: Event);
    fn tick(&mut self) -> Result<()>;
    fn is_preparing(&self) -> bool;
    /// The title's memory, on a platform that runs the title on an emulated CPU. A front end
    /// inspects and patches a running title through it.
    fn memory(&mut self) -> Option<&mut dyn GuestMemory> {
        None
    }
    /// The title's heap, on a platform that runs the title on a Java VM. A front end inspects and
    /// patches a running title through it.
    fn java_heap(&self) -> Option<&dyn JavaHeap> {
        None
    }
}

/// Opt-in CPU data access observation. Addresses are guest addresses, not host pointers.
#[derive(Clone, Copy, Debug)]
pub struct WatchSpec { pub address: u32, pub width: u8 }
impl WatchSpec {
    pub fn valid(self) -> bool { matches!(self.width, 1 | 2 | 4) && self.address.checked_add(u32::from(self.width)).is_some() }
    pub fn overlaps(self, address: u32, width: u8) -> bool {
        u64::from(address) < u64::from(self.address) + u64::from(self.width)
            && u64::from(self.address) < u64::from(address) + u64::from(width)
    }
}
#[derive(Clone, Debug)]
pub struct WatchAccess {
    pub sequence: u64, pub pc: u32, pub cpsr: u32, pub registers: [u32; 16],
    pub instruction: Option<u32>, pub instruction_width: u8,
    pub address: u32, pub width: u8, pub write: bool, pub before: u32, pub after: u32,
}
#[derive(Clone, Debug)]
pub struct WatchReport {
    pub spec: WatchSpec, pub images: Vec<Range<u32>>,
    pub reads: u64, pub writes: u64, pub accesses: Vec<WatchAccess>,
}
/// One-shot, data-only copy at a guarded Thumb instruction. No code is patched.
/// While armed, the interpreter observes instruction boundaries. Guards are
/// rechecked immediately before the copy and when starting an execution slice.
#[derive(Clone, Debug)]
pub struct GuardedCopySpec {
    pub pc: u32,
    pub instruction: u16,
    pub source: u32,
    pub destination: u32,
    pub limit: u32,
    /// (address, width, expected value), all in guest address space.
    pub guards: Vec<(u32, u8, u32)>,
}
#[derive(Clone, Copy, Debug, Default)]
pub struct GuardedCopyReport {
    /// 0 idle, 1 armed, 2 applied, 3 refused, 4 cancelled.
    pub status: u32,
    pub pc: u32,
    pub before: u32,
    pub after: u32,
    pub total: u32,
}
/// Memory of a title that runs on an emulated CPU.
pub trait GuestMemory: ByteRead + ByteWrite {
    /// Address ranges holding the title's own data: its loaded image and the heap blocks it has
    /// allocated.
    fn data_ranges(&self) -> Result<Vec<Range<u32>>>;
    fn watch_start(&mut self, _spec: WatchSpec) -> bool { false }
    fn watch_stop(&mut self) -> Option<WatchReport> { None }
    fn guarded_copy_arm(&mut self, _spec: GuardedCopySpec) -> bool { false }
    fn guarded_copy_cancel(&mut self) {}
    fn guarded_copy_report(&self) -> GuardedCopyReport { GuardedCopyReport::default() }
}

/// A place in a Java heap that holds an integer: a static field of a class, or a field or an
/// array element of an object. `index` counts the integer places of its class or object.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub enum HeapSlot {
    Static { class: String, index: u32 },
    Object { identity: usize, index: u32 },
}

/// Heap of a title that runs on a Java VM. Integers are its `boolean`, `byte`, `char`, `short`,
/// `int` and `long` values, each with its descriptor character.
pub trait JavaHeap {
    /// Calls `visit` with every integer the heap holds.
    fn visit_integers(&self, visit: &mut dyn FnMut(HeapSlot, u8, i64)) -> Result<()>;
    /// The integers in `slots`, `None` for a slot that is gone.
    fn get_integers(&self, slots: &[HeapSlot]) -> Result<Vec<Option<i64>>>;
    /// Stores `value` in `slot`, converted to the slot's type. False when the slot is gone.
    fn put_integer(&self, slot: &HeapSlot, value: i64) -> Result<bool>;
}

pub struct ProfileSample {
    /// Leaf-first call stack: [pc, lr, lr_prev, ...].
    pub stack: Vec<u32>,
    pub count: u64,
}

/// Called periodically during execution with a batch of samples that the
/// profiler accumulated since the previous flush. The callback also fires once
/// more when the runtime shuts down to drain anything still in the buffer.
pub type ProfileCallback = Box<dyn FnMut(Vec<ProfileSample>) + Send + Sync>;

pub const DEFAULT_PHONE_NUMBER: &str = "01000000000";

#[derive(Default)]
pub struct Options {
    /// `None` reports `DEFAULT_PHONE_NUMBER`.
    pub phone_number: Option<String>,
    pub enable_gdbserver: bool,
    pub aot: Option<Box<dyn CompiledExecutor>>,
    pub profile: Option<ProfileCallback>,
}

pub fn extract_zip(zip: &[u8]) -> Result<BTreeMap<String, Vec<u8>>> {
    extern crate std; // XXX

    use std::io::{Cursor, Read};
    use zip::ZipArchive;

    let mut archive = ZipArchive::new(Cursor::new(zip)).map_err(|x| WieError::FatalError(format!("Invalid zip archive: {x}")))?;

    (0..archive.len())
        .filter_map(|x| {
            let mut file = match archive.by_index(x) {
                Ok(file) => file,
                Err(err) => return Some(Err(WieError::FatalError(format!("Failed to read zip entry {x}: {err}")))),
            };
            if !file.is_file() {
                return None;
            }
            let name = match file.name() {
                Ok(name) => name.into_owned(),
                Err(err) => return Some(Err(WieError::FatalError(format!("Failed to read zip entry name {x}: {err}")))),
            };

            let mut data = Vec::new();
            if let Err(err) = file.read_to_end(&mut data) {
                return Some(Err(WieError::FatalError(format!("Failed to read zip entry {name}: {err}"))));
            }

            Some(Ok((name, data)))
        })
        .collect::<Result<_>>()
}
