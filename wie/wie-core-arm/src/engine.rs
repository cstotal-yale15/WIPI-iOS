mod arm32_cpu;
mod debugged_arm32_cpu;

use wie_core_arm_aot::{CompiledArtifact, PreparationFuture};
use wie_util::{AsAny, Result};

pub use arm32_cpu::Arm32CpuEngine;
pub(crate) use arm32_cpu::EmulatedMemory;
pub use debugged_arm32_cpu::DebuggedArm32CpuEngine;
pub(crate) use debugged_arm32_cpu::{DebugBreakpointKind, DebugInner, DebugSignal, DebugStopReason};

/// What an SVC stub starts with: push {r4}; ldr r4, [pc, #8]; mov r12, r4; pop {r4}. Its `svc`, its return
/// and the id the load reads follow.
pub const SVC_STUB_ENTRY: [u8; 8] = [0x10, 0xb4, 0x02, 0x4c, 0xa4, 0x46, 0x10, 0xbc];
/// bx lr
pub const SVC_STUB_RETURN: [u8; 2] = [0x70, 0x47];

pub enum EngineStopReason {
    End,
    Yield,
    Svc { category: u32, lr: u32, spsr: u32 },
}

pub struct EngineRunResult {
    pub stop_reason: EngineStopReason,
    /// Instructions run; a compiled executor that does not count its instructions consumes none.
    pub budget_consumed: u32,
}

pub trait ArmEngine: Send + AsAny {
    fn run(&mut self, end: u32, count: u32) -> Result<EngineRunResult>;
    fn watch_start(&mut self, _spec: wie_backend::WatchSpec) -> bool { false }
    fn watch_stop(&mut self) -> Option<wie_backend::WatchReport> { None }
    fn guarded_copy_arm(&mut self, _spec: wie_backend::GuardedCopySpec) -> bool { false }
    fn guarded_copy_cancel(&mut self) {}
    fn guarded_copy_report(&self) -> wie_backend::GuardedCopyReport { wie_backend::GuardedCopyReport::default() }
    fn reg_write(&mut self, reg: ArmRegister, value: u32);
    fn reg_read(&self, reg: ArmRegister) -> u32;
    fn mem_map(&mut self, address: u32, size: usize, permission: MemoryPermission);
    fn mem_write(&mut self, address: u32, data: &[u8]) -> Result<()>;
    fn mem_read(&mut self, address: u32, size: usize, result: &mut [u8]) -> Result<usize>;
    fn is_mapped(&self, address: u32, size: usize) -> bool;
    fn record_image(&mut self, address: u32, size: usize);
    fn begin_preparation(&mut self) -> Result<Option<PreparationFuture>>;
    fn is_preparing(&self) -> bool;
    fn finish_preparation(&mut self, result: Result<CompiledArtifact>);
}

#[allow(clippy::enum_variant_names)]
pub enum MemoryPermission {
    ReadExecute = 5,
    ReadWrite = 6,
    ReadWriteExecute = 7,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub enum ArmRegister {
    R0,
    R1,
    R2,
    R3,
    R4,
    R5,
    R6,
    R7,
    R8,
    SB,
    SL,
    FP,
    IP,
    SP,
    LR,
    PC,
    Cpsr,
}
