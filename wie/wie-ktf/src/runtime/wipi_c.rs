use alloc::{boxed::Box, vec};

use jvm::Jvm;
use wie_backend::System;
use wie_core_arm::{ArmCore, EmulatedFunction, EmulatedFunctionParam, ResultWriter, SvcId};
use wie_util::{Result, WieError};
use wie_wipi_c::{MethodBody, WIPICContext, WIPICMethodBody, WIPICResult};

use crate::runtime::SVC_CATEGORY_WIPIC;
use crate::runtime::svc_ids::{WIPICKernelMethodId, WIPICTableId};

mod context;
pub mod interface;
mod method_table;
mod plugin;
mod user_memory;

pub use context::KtfWIPICContext;

struct WIPICMethodResult {
    result: WIPICResult,
}

impl ResultWriter<WIPICMethodResult> for WIPICMethodResult {
    fn write(self, core: &mut ArmCore, next_pc: u32) -> Result<()> {
        core.write_return_value(&self.result.results)?;
        core.set_next_pc(next_pc)?;

        Ok(())
    }
}

struct CMethodProxy {
    context: KtfWIPICContext,
    body: WIPICMethodBody,
}

#[async_trait::async_trait]
impl EmulatedFunction<(), WIPICMethodResult, ()> for CMethodProxy {
    async fn call(&self, core: &mut ArmCore, _: &mut ()) -> Result<WIPICMethodResult> {
        let a0 = u32::get(core, 0);
        let a1 = u32::get(core, 1);
        let a2 = u32::get(core, 2);
        let a3 = u32::get(core, 3);
        let a4 = u32::get(core, 4);
        let a5 = u32::get(core, 5);
        let a6 = u32::get(core, 6);
        let a7 = u32::get(core, 7);
        let a8 = u32::get(core, 8);

        let result = self
            .body
            .call(&mut self.context.clone(), vec![a0, a1, a2, a3, a4, a5, a6, a7, a8].into_boxed_slice())
            .await?;

        Ok(WIPICMethodResult { result })
    }
}

struct ProbeCallback(wie_backend::offline_probe::Callback);

#[async_trait::async_trait]
impl MethodBody<WieError> for ProbeCallback {
    async fn call(&self, context: &mut dyn WIPICContext, _: Box<[u32]>) -> Result<WIPICResult> {
        context.system().sleep(1).await;
        let status = context.system().platform().offline_probe().and_then(|p| p.complete_callback(self.0));
        if let Some((args, count)) = status {
            context.call_function(self.0.address, &args[..count]).await?;
        }
        Ok(WIPICResult { results: vec![] })
    }
}

async fn handle_wipic_svc(core: &mut ArmCore, (system, jvm): &mut (System, Jvm), id: SvcId) -> Result<()> {
    let _frame = jvm.push_native_frame(&[]);
    let table_id = WIPICTableId::try_from(id.0 >> 16)?;
    let function_id = id.0 as u16;
    let (_, lr) = core.read_pc_lr()?;
    if table_id == WIPICTableId::Kernel && function_id == WIPICKernelMethodId::Reserved1 as u16 {
        return interface::get_wipic_interfaces(core, &mut KtfWIPICContext::new(core.clone(), system.clone(), jvm.clone()))
            .await?
            .write(core, lr);
    }

    if table_id == WIPICTableId::Kernel && function_id == WIPICKernelMethodId::Reserved4 as u16 {
        let (ptr_name, ptr_major, ptr_minor) = (u32::get(core, 0), u32::get(core, 3), u32::get(core, 4));
        let mut context = KtfWIPICContext::new(core.clone(), system.clone(), jvm.clone());
        return interface::get_dll_interface(core, &mut context, ptr_name, ptr_major, ptr_minor)?.write(core, lr);
    }

    if table_id == WIPICTableId::Net
        && let Some(probe) = system.platform().offline_probe()
        && probe.enabled()
    {
        // Only read the stack arguments declared for this API, not arbitrary memory.
        let count = match function_id { 0 | 2 => 2, 1 => 0, 3 => 5, 4 | 5 | 13 | 14 | 31 | 32 => 3, 6 | 33 => 1, 30 => 6, _ => 4 };
        let mut args = [0; 6];
        for (i, arg) in args.iter_mut().take(count).enumerate() { *arg = core.read_param(i)?; }
        if let Some(reply) = probe.dispatch(function_id, lr, args, core) {
            if let Some(callback) = reply.callback {
                let mut context = KtfWIPICContext::new(core.clone(), system.clone(), jvm.clone());
                context.spawn(Box::new(ProbeCallback(callback)))?;
            }
            return WIPICMethodResult { result: WIPICResult { results: vec![reply.value] } }.write(core, lr);
        }
    }
    tracing::trace!("WIPIC {}:{function_id} from {lr:#x}", id.0 >> 16);
    let body = method_table::get_method_body(table_id, function_id)
        .ok_or_else(|| WieError::FatalError(alloc::format!("Unknown KTF WIPIC SVC id {:#x}", id.0)))?;

    EmulatedFunction::call(
        &CMethodProxy {
            context: KtfWIPICContext::new(core.clone(), system.clone(), jvm.clone()),
            body,
        },
        core,
        &mut (),
    )
    .await?
    .write(core, lr)
}

pub fn register_wipic_svc_handler(core: &mut ArmCore, system: &System, jvm: &Jvm) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_WIPIC, handle_wipic_svc, &(system.clone(), jvm.clone()))
}

#[cfg(test)]
mod tests {
    use alloc::{boxed::Box, sync::Arc};
    use core::sync::atomic::{AtomicUsize, Ordering};

    use test_utils::{TestPlatform, run_jvm_test_with_system};
    use wipi_types::{
        ktf::wipic::{WIPICGraphicsInterface, WIPICInterface},
        wipic::WIPICFramebuffer,
    };

    use wie_backend::Options;
    use wie_core_arm::{Allocator, ArmCore};
    use wie_util::{Result, read_generic, write_generic};

    use super::{SVC_CATEGORY_WIPIC, WIPICKernelMethodId, WIPICTableId, register_wipic_svc_handler};

    #[test]
    fn native_screen_flush_presents_guest_framebuffer() -> Result<()> {
        let paints = Arc::new(AtomicUsize::new(0));
        let observed_paints = paints.clone();
        let platform = TestPlatform::with_paint_handler(move |image| {
            assert_eq!((image.width(), image.height()), (3, 2));
            let expected = [(255, 0, 0), (0, 255, 0)][observed_paints.fetch_add(1, Ordering::Relaxed)];
            let pixel = image.get_pixel(2, 1);
            assert_eq!((pixel.r, pixel.g, pixel.b), expected);
        });
        run_jvm_test_with_system(Box::new([]), Box::new(platform), |jvm, system| async move {
            system.platform().screen().resize(3, 2).unwrap();
            let mut core = ArmCore::new(Options::default()).unwrap();
            Allocator::init(&mut core).unwrap();
            let mut registers = core.save_context();
            registers.sp = Allocator::alloc(&mut core, 0x100).unwrap() + 0x100;
            core.restore_context(&registers);
            register_wipic_svc_handler(&mut core, &system, &jvm).unwrap();
            let get_interfaces = core
                .make_svc_stub(SVC_CATEGORY_WIPIC, WIPICTableId::Kernel.function_id(WIPICKernelMethodId::Reserved1))
                .unwrap();
            let interfaces: u32 = core.run_function(get_interfaces, &[]).await.unwrap();
            let interfaces: WIPICInterface = read_generic(&core, interfaces).unwrap();
            let graphics: WIPICGraphicsInterface = read_generic(&core, interfaces.graphics_interface).unwrap();
            let framebuffer: u32 = core.run_function(graphics.get_screen_framebuffer, &[0]).await.unwrap();
            let framebuffer_data: u32 = read_generic(&core, framebuffer).unwrap();
            let framebuffer: WIPICFramebuffer = read_generic(&core, framebuffer_data + 8).unwrap();
            let pixels: u32 = read_generic(&core, framebuffer.buf.0).unwrap();
            let flush: u32 = read_generic(&core, interfaces.interface_12 + 4).unwrap();
            for color in [0xf800u16, 0x07e0u16] {
                write_generic(&mut core, pixels + 8 + 10, color).unwrap();
                core.run_function::<u32>(flush, &[]).await.unwrap();
            }
            Ok(())
        })?;
        assert_eq!(paints.load(Ordering::Relaxed), 2);
        Ok(())
    }
}
