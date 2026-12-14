//! The platform side of the older KTF relocatable modules (`runtime::relocatable` reads the image).
//!
//! Such a module does not ask for the interfaces the current clients use. Its entry asks one
//! function for an interface by name ("MNInterface", a table of platform calls by slot), and its
//! compiled code calls six routines through a table in its own segment that the platform fills:
//!
//! ```text
//! routine 0, 1  invoke: r0 = method record; the callee gets its body in r0, the arguments from r1
//! routine 2     monitor enter (an object, or a class record for a static synchronized method)
//! routine 3     monitor exit
//! routine 4     poll
//! routine 5     monitor enter for a synchronized block
//! ```
//!
//! The running thread is a block the module reaches through `fp` (r11) and through a cell in its
//! segment header; it is the thread's `KtfJvmThreadContext`, read as [`ModuleThreadContext`]. The
//! module dispatches virtual calls through the JVM context's vtable table at `+0x38`, parks its own
//! stack while it calls the platform on the stack at `+0x34`, and keeps its exception handlers as a
//! chain of frame records from `+0x2c` ([`HandlerRecord`]): a handler is found by the label a record
//! holds against the method's exception table, and resumed like a `setjmp` with the target label.
//!
//! Its classes are records of the same shape the platform uses, except that what they name — a
//! parent, an interface, a caught class — is a cell (`index << 1 | 1` into the module's name table)
//! and instance field offsets start at zero in every class. Linking them rewrites both, so every
//! class can be registered when the module loads and found by the JVM like any other.

use alloc::{boxed::Box, format, string::String, vec::Vec};
use core::mem::{offset_of, size_of};

use bytemuck::{Pod, Zeroable};
use jvm::{ClassInstance, JavaError, Jvm, Result as JvmResult};
use jvm_types::{FieldAccessFlags, MethodAccessFlags};
use wipi_types::ktf::java::{
    JavaClass as RawJavaClass, JavaClassDescriptor as RawJavaClassDescriptor, JavaClassInstance as RawJavaClassInstance,
    JavaFieldDefinition as RawJavaField, JavaMethodDefinition as RawJavaMethod, JavaMethodExceptionTableEntry as RawJavaMethodExceptionTableEntry,
};

use wie_core_arm::{Allocator, ArmCore, EmulatedFunction, SvcId};
use wie_jvm_support::JvmSupport;
use wie_util::{ByteRead, ByteWrite, Result, WieError, read_generic, read_null_terminated_string_bytes, read_null_terminated_table, write_generic};

use crate::runtime::{
    SVC_CATEGORY_MODULE,
    java::{
        interface::{find_java_method, java_array_new, java_class_load, java_is_instance, java_new, java_throw, java_throw_instance},
        jvm_support::{
            JavaClassDefinition, JavaClassInstance, JavaMethod, JavaMethodResult, JavaVtable, KtfJvmSupport, KtfJvmSupportContext,
            SUPPORT_CONTEXT_BASE,
        },
    },
    svc_ids::ModuleSvcId,
    with_arm_context,
};

/// Segment-header words: the class table descriptor, the name table, the routine table, the bounds
/// of the module's pointer table, the running thread's cell and the entry.
const CLASS_TABLE: u32 = 0x00;
const NAMES: u32 = 0x10;
const ROUTINES: u32 = 0x14;
const STATIC_BASE: u32 = 0x18;
const SEGMENT_END: u32 = 0x1c;
const THREAD_CELL: u32 = 0x20;
const ENTRY: u32 = 0x24;

/// The interface the entry asks for has this many slots.
const INTERFACE_SLOTS: u32 = 32;

/// `pop {r2, r3}; ldr r0, [r0]; bx r0` — the invoke routine, entered with the method record in r0
/// and the first two arguments pushed — then `bx lr`, the poll routine and the root visitor.
const ROUTINE_CODE: [u8; 8] = [0x0c, 0xbc, 0x00, 0x68, 0x00, 0x47, 0x70, 0x47];
const RETURN_OFFSET: u32 = 6;

/// The most of a thread's free stack a call leaves to the module's own frames; the rest, below, is
/// where the module calls the platform from.
const PLATFORM_STACK_RESERVE: u32 = 0x40000;

/// A constant String in the module: a self-pointing object header and its class tag.
const STRING_TAG: u32 = 0x280;

/// The running thread, as a module reads it.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct ModuleThreadContext {
    unk: [u32; 9],
    java_sp: u32,
    unk2: u32,
    ptr_handler: u32,
    unk3: u32,
    platform_sp: u32,
    ptr_dispatch_base: u32,
}

/// What every handler record starts with: the method it belongs to and the record before it. A
/// method without an exception table (a synchronized one) keeps no more than this.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HandlerLink {
    ptr_method: u32,
    this: u32,
    ptr_previous: u32,
    unk: u32,
}

/// The record a method with an exception table keeps: the label it is at and the registers to
/// resume a handler with.
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct HandlerRecord {
    link: HandlerLink,
    label: u32,
    unk: u32,
    sp: u32,
    lr: u32,
    r4_r7: [u32; 4],
    r8: u32,
    sb: u32,
    ptr_exception: u32,
    sl: u32,
}

/// What a call into the module saved of the thread, to put back when it returns.
pub struct ModuleCall {
    ptr_thread_context: u32,
    saved: ModuleThreadContext,
    fp: u32,
}

/// Runs a relocated module's entry and links what it publishes: its routines, its String
/// constants and its classes.
pub async fn load_module(core: &mut ArmCore, jvm: &Jvm, segment: u32, image_end: u32) -> Result<()> {
    core.register_svc_handler(SVC_CATEGORY_MODULE, handle_module_svc, jvm)?;

    let ptr_routine_code = Allocator::alloc(core, ROUTINE_CODE.len() as u32)?;
    core.write_bytes(ptr_routine_code, &ROUTINE_CODE)?;
    let invoke = ptr_routine_code | 1;
    let poll = (ptr_routine_code + RETURN_OFFSET) | 1;
    let monitor_enter = core.make_svc_stub(SVC_CATEGORY_MODULE, ModuleSvcId::MonitorEnter)?;
    let monitor_exit = core.make_svc_stub(SVC_CATEGORY_MODULE, ModuleSvcId::MonitorExit)?;
    let ptr_routines: u32 = read_generic(core, segment + ROUTINES)?;
    for (index, routine) in [invoke, invoke, monitor_enter, monitor_exit, poll, monitor_enter].into_iter().enumerate() {
        write_generic(core, ptr_routines + (index * size_of::<u32>()) as u32, routine)?;
    }

    // An object header holds its class as an offset from the class base, which the module's own
    // dispatch shifts back unsigned: every class, the module's in its image among them, has to lie
    // above the base. The segment is below every class the module or the platform defines.
    let mut support: KtfJvmSupportContext = read_generic(core, SUPPORT_CONTEXT_BASE)?;
    support.ptr_class_base = segment;
    support.ptr_module_thread_cell = segment + THREAD_CELL;
    write_generic(core, SUPPORT_CONTEXT_BASE, support)?;
    write_generic(core, segment + THREAD_CELL, support.ptr_current_jvm_thread_context)?;

    let ptr_get_interface = Allocator::alloc(core, size_of::<u32>() as u32)?;
    let get_interface = core.make_svc_stub(SVC_CATEGORY_MODULE, ModuleSvcId::GetInterface)?;
    write_generic(core, ptr_get_interface, get_interface)?;

    let entry: u32 = read_generic(core, segment + ENTRY)?;
    tracing::debug!("Call module entry at {entry:#x}");
    let result: u32 = core
        .run_function(entry, &[ptr_get_interface])
        .await
        .map_err(|error| with_arm_context(core, error))?;
    if result != 0 {
        return Err(WieError::FatalError(format!("Module entry failed with code {result:#x}")));
    }

    intern_constants(core, jvm, segment, image_end).await?;
    link_classes(core, jvm, segment, image_end).await?;

    // The module keeps no root table of its own: what it holds is on its stack or in its classes.
    write_generic(
        core,
        SUPPORT_CONTEXT_BASE + offset_of!(KtfJvmSupportContext, ptr_visit_gc_root) as u32,
        poll,
    )?;

    Ok(())
}

/// The module's String constants are objects of its own image; each one its pointer table names is
/// replaced by the JVM's interned string of the same text.
async fn intern_constants(core: &mut ArmCore, jvm: &Jvm, segment: u32, image_end: u32) -> Result<()> {
    let static_base: u32 = read_generic(core, segment + STATIC_BASE)?;
    let segment_end: u32 = read_generic(core, segment + SEGMENT_END)?;

    let mut count = 0;
    for at in (static_base..segment_end).step_by(size_of::<u32>()) {
        let ptr: u32 = read_generic(core, at)?;
        if let Some(string) = intern_constant(core, jvm, ptr, segment, image_end).await? {
            write_generic(core, at, string)?;
            count += 1;
        }
    }
    tracing::debug!("Interned {count} module string constants");

    Ok(())
}

/// The interned string for a String constant of the module at `ptr`, if that is one.
async fn intern_constant(core: &mut ArmCore, jvm: &Jvm, ptr: u32, segment: u32, image_end: u32) -> Result<Option<u32>> {
    if ptr < segment || !ptr.is_multiple_of(4) || ptr + 20 > image_end {
        return Ok(None);
    }
    let [header, tag, ptr_value, offset, length]: [u32; 5] = read_generic(core, ptr)?;
    if header != ptr + 4 || tag != STRING_TAG {
        return Ok(None);
    }

    let ptr_chars: u32 = read_generic(core, ptr_value)?;
    let mut bytes = alloc::vec![0u8; (length * 2) as usize];
    core.read_bytes(ptr_chars + 8 + offset * 2, &mut bytes)?;
    let chars = bytes.chunks(2).map(|x| u16::from_le_bytes([x[0], x[1]])).collect::<Vec<_>>();

    match jvm.intern_string(&chars).await {
        Ok(string) => Ok(Some(KtfJvmSupport::class_instance_raw(&string))),
        Err(x) => Err(JvmSupport::to_wie_err(jvm, x).await),
    }
}

/// The name a module class entry stands for: a cell names it through the name table, anything else
/// is a class record.
fn entry_class_name(core: &ArmCore, names: u32, entry: u32) -> Result<String> {
    if entry & 1 == 1 {
        let ptr_name: u32 = read_generic(core, names + (entry >> 1) * size_of::<u32>() as u32)?;
        Ok(String::from_utf8_lossy(&read_null_terminated_string_bytes(core, ptr_name)?).into_owned())
    } else {
        JavaClassDefinition::from_raw(entry, core).name()
    }
}

/// Links and registers every class of the module, each after the module classes it extends or
/// implements. Array classes are only named, never linked: the JVM makes its own.
async fn link_classes(core: &mut ArmCore, jvm: &Jvm, segment: u32, image_end: u32) -> Result<()> {
    let names: u32 = read_generic(core, segment + NAMES)?;
    let ptr_descriptor: u32 = read_generic(core, segment + CLASS_TABLE)?;
    let [ptr_table, _, buckets]: [u32; 3] = read_generic(core, ptr_descriptor)?;

    let mut pending = Vec::new();
    for bucket in 0..buckets {
        let ptr_class: u32 = read_generic(core, ptr_table + bucket * size_of::<u32>() as u32)?;
        if ptr_class == 0 {
            continue;
        }
        let name = JavaClassDefinition::from_raw(ptr_class, core).name()?;
        if !name.starts_with('[') {
            pending.push((ptr_class, name));
        }
    }

    loop {
        let mut linked = false;
        let mut index = 0;
        while index < pending.len() {
            let ptr_class = pending[index].0;
            let raw: RawJavaClass = read_generic(core, ptr_class)?;
            let descriptor: RawJavaClassDescriptor = read_generic(core, raw.ptr_descriptor)?;

            let mut supertypes = Vec::with_capacity(descriptor.interface_count as usize + 1);
            if descriptor.ptr_parent_class != 0 {
                supertypes.push(descriptor.ptr_parent_class);
            }
            for interface in 0..descriptor.interface_count as u32 {
                supertypes.push(read_generic(core, descriptor.ptr_interfaces + interface * size_of::<u32>() as u32)?);
            }
            let supertype_names = supertypes
                .iter()
                .map(|&entry| entry_class_name(core, names, entry))
                .collect::<Result<Vec<_>>>()?;
            if supertype_names.iter().any(|name| pending.iter().any(|(_, x)| x == name)) {
                index += 1;
                continue;
            }

            let (_, name) = pending.remove(index);
            linked = true;
            if let Err(error) = link_class(core, jvm, ptr_class, descriptor, &supertype_names, (segment, image_end)).await {
                tracing::warn!("Module class {name} not linked: {error}");
            }
        }
        if !linked {
            break;
        }
    }
    for (_, name) in pending {
        tracing::warn!("Module class {name} not linked: its supertypes depend on it");
    }

    Ok(())
}

async fn link_class(
    core: &mut ArmCore,
    jvm: &Jvm,
    ptr_class: u32,
    mut descriptor: RawJavaClassDescriptor,
    supertype_names: &[String],
    (segment, image_end): (u32, u32),
) -> Result<()> {
    let mut supertypes = Vec::with_capacity(supertype_names.len());
    for name in supertype_names {
        let class = match jvm.resolve_class(name).await {
            Ok(x) => x,
            Err(x) => return Err(JvmSupport::to_wie_err(jvm, x).await),
        };
        supertypes.push(KtfJvmSupport::class_definition_raw(&*class.definition)?);
    }

    let raw: RawJavaClass = read_generic(core, ptr_class)?;
    let mut interfaces = &supertypes[..];
    let mut parent_field_size = 0;
    if descriptor.ptr_parent_class != 0 {
        descriptor.ptr_parent_class = supertypes[0];
        parent_field_size = JavaClassDefinition::from_raw(supertypes[0], core).field_size()? as u32;
        interfaces = &supertypes[1..];
    }
    for (index, &interface) in interfaces.iter().enumerate() {
        write_generic(core, descriptor.ptr_interfaces + (index * size_of::<u32>()) as u32, interface)?;
    }

    // Instance fields are laid out after the parent's. A static field of an object type that starts
    // with a value is a constant: a String of the module, or a value the module's compiler left
    // that is no object at all (텐가이's two `static final String`s) and that nothing reads, the
    // compiled code using the constant itself.
    if descriptor.ptr_fields_or_element_type != 0 {
        for ptr_field in read_null_terminated_table(core, descriptor.ptr_fields_or_element_type)? {
            let mut field: RawJavaField = read_generic(core, ptr_field)?;
            if !FieldAccessFlags::from_bits_truncate(field.access_flags as _).contains(FieldAccessFlags::STATIC) {
                field.offset_or_value += parent_field_size;
            } else if field.offset_or_value != 0 && matches!(KtfJvmSupport::read_name(core, field.ptr_name)?.descriptor().as_bytes()[0], b'L' | b'[')
            {
                let value = intern_constant(core, jvm, field.offset_or_value, segment, image_end).await?;
                if value.is_none() {
                    let name = KtfJvmSupport::read_name(core, field.ptr_name)?;
                    tracing::warn!(
                        "Static {name} starts with {:#x}, which is no object; starting it null",
                        field.offset_or_value
                    );
                }
                field.offset_or_value = value.unwrap_or(0);
            } else {
                continue;
            }
            write_generic(core, ptr_field, field)?;
        }
    }
    descriptor.fields_size += parent_field_size as u16;
    write_generic(core, raw.ptr_descriptor, descriptor)?;

    let class = JavaClassDefinition::from_raw(ptr_class, core);
    let vtable = JavaVtable::new(core, &class)?;
    write_generic(core, ptr_class + offset_of!(RawJavaClass, ptr_vtable) as u32, vtable.ptr_raw)?;
    write_generic(core, ptr_class + offset_of!(RawJavaClass, vtable_count) as u32, vtable.len()? as u16)?;

    let class_loader = jvm
        .get_static_field("net/wie/KtfClassLoader", "instance", "Lnet/wie/KtfClassLoader;")
        .await;
    let result = match class_loader {
        Ok(class_loader) => jvm.register_class(Box::new(class), Some(class_loader)).await,
        Err(x) => Err(x),
    };
    if let Err(x) = result {
        return Err(JvmSupport::to_wie_err(jvm, x).await);
    }

    Ok(())
}

/// Prepares the running thread for a call into the module: a handler chain of its own, the stack
/// it calls the platform from and `fp` on the thread block. `None` for any other client.
pub fn enter_call(core: &mut ArmCore) -> Result<Option<ModuleCall>> {
    let support: KtfJvmSupportContext = read_generic(core, SUPPORT_CONTEXT_BASE)?;
    if support.ptr_module_thread_cell == 0 {
        return Ok(None);
    }

    let ptr_thread_context = support.ptr_current_jvm_thread_context;
    let saved: ModuleThreadContext = read_generic(core, ptr_thread_context)?;
    let mut context = core.save_context();
    let sp = context.sp;
    let (stack_base, _) = core
        .thread_stacks()
        .into_iter()
        .find(|&(base, end)| (base..=end).contains(&sp))
        .ok_or_else(|| WieError::FatalError(format!("Module call outside a thread stack (sp {sp:#x})")))?;

    let mut thread = saved;
    thread.ptr_handler = 0;
    thread.platform_sp = (sp - ((sp - stack_base) / 2).min(PLATFORM_STACK_RESERVE)) & !7;
    thread.ptr_dispatch_base = support.ptr_class_base;
    write_generic(core, ptr_thread_context, thread)?;

    let fp = context.fp;
    context.fp = ptr_thread_context;
    core.restore_context(&context);

    Ok(Some(ModuleCall {
        ptr_thread_context,
        saved,
        fp,
    }))
}

/// Puts back what [`enter_call`] changed, whether the call returned or threw.
pub fn leave_call(core: &mut ArmCore, call: ModuleCall) -> Result<()> {
    let mut thread: ModuleThreadContext = read_generic(core, call.ptr_thread_context)?;
    thread.java_sp = call.saved.java_sp;
    thread.ptr_handler = call.saved.ptr_handler;
    thread.platform_sp = call.saved.platform_sp;
    write_generic(core, call.ptr_thread_context, thread)?;

    let mut context = core.save_context();
    context.fp = call.fp;
    core.restore_context(&context);

    Ok(())
}

/// The module's thread cell when a module is loaded, which is what decides how an exception is caught.
pub fn module_thread_cell(core: &ArmCore) -> Result<Option<u32>> {
    let support: KtfJvmSupportContext = read_generic(core, SUPPORT_CONTEXT_BASE)?;

    Ok((support.ptr_module_thread_cell != 0).then_some(support.ptr_module_thread_cell))
}

/// Finds the handler for an exception in the frames the current call into the module keeps, and
/// resumes it; synchronized methods unwound on the way give up their monitors. Without one, the
/// exception goes on to the caller of the call.
pub async fn catch(core: &mut ArmCore, jvm: &Jvm, thread_cell: u32, exception: Box<dyn ClassInstance>) -> Result<JavaMethodResult> {
    let names: u32 = read_generic(core, thread_cell - THREAD_CELL + NAMES)?;
    let ptr_thread_context = KtfJvmSupport::current_thread_context(core)?;
    let thread: ModuleThreadContext = read_generic(core, ptr_thread_context)?;
    let raw_exception = KtfJvmSupport::class_instance_raw(&exception);

    let mut ptr_record = thread.ptr_handler;
    while ptr_record != 0 {
        let link: HandlerLink = read_generic(core, ptr_record)?;
        let method: RawJavaMethod = read_generic(core, link.ptr_method)?;

        if method.exception_table_count > 0 {
            let record: HandlerRecord = read_generic(core, ptr_record)?;
            for index in 0..method.exception_table_count as u32 {
                let ptr_entry: u32 = read_generic(core, method.fn_body_native_or_exception_table + index * size_of::<u32>() as u32)?;
                let entry: RawJavaMethodExceptionTableEntry = read_generic(core, ptr_entry)?;
                if entry.from_pc > record.label || record.label >= entry.to_pc {
                    continue;
                }
                if entry.ptr_class != 0 && !jvm.is_instance(&*exception, &entry_class_name(core, names, entry.ptr_class)?) {
                    continue;
                }

                tracing::debug!(
                    "Module exception handler found: label {:#x}, method {:#x}, record {ptr_record:#x}, resume {:#x}, sp {:#x}",
                    entry.target,
                    link.ptr_method,
                    record.lr,
                    record.sp
                );
                write_generic(core, ptr_thread_context + offset_of!(ModuleThreadContext, ptr_handler) as u32, ptr_record)?;
                write_generic(core, ptr_record + offset_of!(HandlerRecord, ptr_exception) as u32, raw_exception)?;

                let mut context = core.save_context();
                context.sp = record.sp;
                [context.r4, context.r5, context.r6, context.r7] = record.r4_r7;
                context.r8 = record.r8;
                context.sb = record.sb;
                context.sl = record.sl;
                context.fp = ptr_thread_context;
                core.restore_context(&context);

                return Ok(JavaMethodResult::new(alloc::vec![entry.target], Some(record.lr)));
            }
        }

        let flags = MethodAccessFlags::from_bits_truncate(method.access_flags);
        if flags.contains(MethodAccessFlags::SYNCHRONIZED) {
            let ptr_object = if flags.contains(MethodAccessFlags::STATIC) {
                method.ptr_class
            } else {
                link.this
            };
            if let Err(error) = release_monitor(core, jvm, ptr_object).await {
                tracing::warn!("Monitor of an unwound method not released: {error}");
            }
        }

        ptr_record = link.ptr_previous;
    }

    Err(WieError::JavaException(raw_exception))
}

/// Every answer goes back as a [`JavaMethodResult`], so that a throw caught in the module resumes
/// at its handler: the dispatch that calls this sets the next instruction from what it returns.
async fn handle_module_svc(core: &mut ArmCore, jvm: &mut Jvm, id: SvcId) -> Result<JavaMethodResult> {
    let word = |value: u32| JavaMethodResult::new(alloc::vec![value], None);
    let none = || JavaMethodResult::new(Vec::new(), None);

    Ok(match ModuleSvcId::try_from(id)? {
        ModuleSvcId::Throw => EmulatedFunction::call(&java_throw, core, jvm).await?,
        ModuleSvcId::ThrowObject => EmulatedFunction::call(&java_throw_instance, core, jvm).await?,
        ModuleSvcId::New => word(EmulatedFunction::call(&java_new, core, jvm).await?),
        ModuleSvcId::ArrayNew => word(EmulatedFunction::call(&array_new, core, jvm).await?),
        ModuleSvcId::ClassLoad => word(EmulatedFunction::call(&java_class_load, core, jvm).await?),
        ModuleSvcId::ClassOf => word(EmulatedFunction::call(&class_of, core, jvm).await?),
        ModuleSvcId::CheckType => word(EmulatedFunction::call(&check_type, core, jvm).await?),
        ModuleSvcId::FindField => word(EmulatedFunction::call(&find_field, core, jvm).await?),
        ModuleSvcId::InitializeClass => EmulatedFunction::call(&initialize_class, core, jvm).await?,
        ModuleSvcId::FindMethod => word(EmulatedFunction::call(&find_method, core, jvm).await?),
        ModuleSvcId::ArrayClassOf => word(EmulatedFunction::call(&array_class_of, core, jvm).await?),
        ModuleSvcId::PrimitiveArrayNew => word(EmulatedFunction::call(&primitive_array_new, core, jvm).await?),
        ModuleSvcId::MultiArrayNew => word(EmulatedFunction::call(&multi_array_new, core, jvm).await?),
        ModuleSvcId::GetInterface => word(EmulatedFunction::call(&get_interface, core, jvm).await?),
        ModuleSvcId::MonitorEnter => {
            EmulatedFunction::call(&monitor_enter, core, jvm).await?;
            none()
        }
        ModuleSvcId::MonitorExit => {
            EmulatedFunction::call(&monitor_exit, core, jvm).await?;
            none()
        }
    })
}

/// The entry's question: an interface by name. Every slot is a platform call; the ones not known
/// fail by name when called.
async fn get_interface(core: &mut ArmCore, _: &mut Jvm, ptr_name: u32, a1: u32, a2: u32) -> Result<u32> {
    let name = String::from_utf8_lossy(&read_null_terminated_string_bytes(core, ptr_name)?).into_owned();
    tracing::debug!("module_get_interface({name}, {a1:#x}, {a2:#x})");

    if name != "MNInterface" {
        tracing::warn!("Unknown module interface {name}");
        return Ok(0);
    }

    let ptr_interface = Allocator::alloc(core, INTERFACE_SLOTS * size_of::<u32>() as u32)?;
    for slot in 0..INTERFACE_SLOTS {
        let stub = core.make_svc_stub(SVC_CATEGORY_MODULE, slot)?;
        write_generic(core, ptr_interface + slot * size_of::<u32>() as u32, stub)?;
    }

    Ok(ptr_interface)
}

async fn array_new(core: &mut ArmCore, jvm: &mut Jvm, ptr_array_class: u32, length: u32) -> Result<u32> {
    tracing::debug!("module_array_new({ptr_array_class:#x}, {length})");

    java_array_new(core, jvm, ptr_array_class, length).await
}

async fn class_of(core: &mut ArmCore, _: &mut Jvm, ptr_object: u32) -> Result<u32> {
    tracing::debug!("module_class_of({ptr_object:#x})");

    read_generic(core, ptr_object + offset_of!(RawJavaClassInstance, ptr_class) as u32)
}

/// An array of primitive or array elements has no element class to check a store against.
async fn check_type(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32, ptr_object: u32) -> Result<u32> {
    tracing::debug!("module_check_type({ptr_class:#x}, {ptr_object:#x})");

    if ptr_class == 0 {
        return Ok(1);
    }

    java_is_instance(core, jvm, ptr_class, ptr_object).await
}

async fn find_field(core: &mut ArmCore, _: &mut Jvm, ptr_class: u32, ptr_name: u32) -> Result<u32> {
    let name = KtfJvmSupport::read_name(core, ptr_name)?;
    tracing::debug!("module_find_field({ptr_class:#x}, {name})");

    let mut class = Some(JavaClassDefinition::from_raw(ptr_class, core));
    while let Some(current) = class {
        for is_static in [true, false] {
            if let Some(field) = current.field(name.name(), name.descriptor(), is_static)? {
                return Ok(field.ptr_raw);
            }
        }
        class = current.parent_class()?;
    }

    tracing::warn!("Field {name} not found from {ptr_class:#x}");
    Ok(0)
}

async fn initialize_class(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32) -> Result<JavaMethodResult> {
    let name = JavaClassDefinition::from_raw(ptr_class, core).name()?;
    tracing::debug!("module_initialize_class({ptr_class:#x}, {name})");

    let result = match jvm.resolve_class(&name).await {
        Ok(class) => jvm.ensure_initialized(&class).await,
        Err(x) => Err(x),
    };
    if let Err(JavaError::JavaException(exception)) = result {
        return JavaMethod::handle_exception(core, jvm, exception).await;
    }

    // The module tests this flag before asking again.
    let mut raw: RawJavaClass = read_generic(core, ptr_class)?;
    raw.unk_flag |= 8;
    write_generic(core, ptr_class, raw)?;

    Ok(JavaMethodResult::new(Vec::new(), None))
}

/// A method by name from a class (a virtual call names the receiver's class, found from the object
/// header and the class base); zero when there is none, which the module throws for.
async fn find_method(core: &mut ArmCore, _: &mut Jvm, ptr_class: u32, ptr_name: u32) -> Result<u32> {
    let name = KtfJvmSupport::read_name(core, ptr_name)?;
    tracing::debug!("module_find_method({ptr_class:#x}, {name})");

    match find_java_method(&JavaClassDefinition::from_raw(ptr_class, core), name.name(), name.descriptor()).await? {
        Some(method) => Ok(method.ptr_raw),
        None => {
            tracing::warn!("Method {name} not found from {ptr_class:#x}");
            Ok(0)
        }
    }
}

async fn array_class_of(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32) -> Result<u32> {
    let name = JavaClassDefinition::from_raw(ptr_class, core).name()?;
    tracing::debug!("module_array_class_of({ptr_class:#x}, {name})");

    let array_name = if name.starts_with('[') {
        format!("[{name}")
    } else {
        format!("[L{name};")
    };
    let _frame = jvm.push_native_frame(&[]);
    match jvm.resolve_class(&array_name).await {
        Ok(class) => KtfJvmSupport::class_definition_raw(&*class.definition),
        Err(x) => Err(JvmSupport::to_wie_err(jvm, x).await),
    }
}

/// `kind` is the JVM's `newarray` type, scaled to a table offset.
async fn primitive_array_new(core: &mut ArmCore, jvm: &mut Jvm, kind: u32, length: u32) -> Result<u32> {
    tracing::debug!("module_primitive_array_new({kind:#x}, {length})");

    let element = match kind >> 2 {
        4 => b'Z',
        5 => b'C',
        6 => b'F',
        7 => b'D',
        8 => b'B',
        9 => b'S',
        10 => b'I',
        11 => b'J',
        _ => return Err(WieError::FatalError(format!("Unknown module array type {kind:#x}"))),
    };

    let array_name = format!("[{}", element as char);
    let ptr_array_class = match jvm.resolve_class(&array_name).await {
        Ok(class) => KtfJvmSupport::class_definition_raw(&*class.definition)?,
        Err(x) => return Err(JvmSupport::to_wie_err(jvm, x).await),
    };

    java_array_new(core, jvm, ptr_array_class, length).await
}

/// `multianewarray`: the lengths are on the module's stack, outermost first.
async fn multi_array_new(core: &mut ArmCore, jvm: &mut Jvm, ptr_class: u32, dimensions: u32, ptr_lengths: u32) -> Result<u32> {
    let name = JavaClassDefinition::from_raw(ptr_class, core).name()?;
    let lengths = (0..dimensions)
        .map(|index| read_generic(core, ptr_lengths + index * size_of::<u32>() as u32))
        .collect::<Result<Vec<u32>>>()?;
    tracing::debug!("module_multi_array_new({name}, {lengths:?})");

    let _frame = jvm.push_native_frame(&[]);
    match new_multi_array(jvm, &name, &lengths).await {
        Ok(array) => Ok(KtfJvmSupport::class_instance_raw(&array)),
        Err(x) => Err(JvmSupport::to_wie_err(jvm, x).await),
    }
}

#[allow(clippy::double_must_use)] // temporary until https://github.com/rust-lang/rust-clippy/issues/17529 fix lands
#[async_recursion::async_recursion]
async fn new_multi_array(jvm: &Jvm, name: &str, lengths: &[u32]) -> JvmResult<Box<dyn ClassInstance>> {
    let mut array = jvm.instantiate_array(&name[1..], lengths[0] as _).await?;
    if lengths.len() > 1 {
        for index in 0..lengths[0] as usize {
            let item = new_multi_array(jvm, &name[1..], &lengths[1..]).await?;
            jvm.store_array(&mut array, index, [item]).await?;
        }
    }

    Ok(array)
}

/// A monitor is an object's, or the class object's for a class record.
async fn monitor_object(core: &ArmCore, jvm: &Jvm, ptr: u32) -> Result<Box<dyn ClassInstance>> {
    let first_word: u32 = read_generic(core, ptr)?;
    if first_word != ptr + 4 {
        return Ok(Box::new(JavaClassInstance::from_raw(ptr, core)));
    }

    let name = JavaClassDefinition::from_raw(ptr, core).name()?;
    match jvm.resolve_class(&name).await {
        Ok(class) => Ok(class.java_class()),
        Err(x) => Err(JvmSupport::to_wie_err(jvm, x).await),
    }
}

async fn release_monitor(core: &ArmCore, jvm: &Jvm, ptr: u32) -> Result<()> {
    let object = monitor_object(core, jvm, ptr).await?;
    match jvm.monitor_exit(&object).await {
        Ok(()) => Ok(()),
        Err(x) => Err(JvmSupport::to_wie_err(jvm, x).await),
    }
}

/// The routines keep every argument register: the module calls them between its own instructions.
async fn monitor_enter(core: &mut ArmCore, jvm: &mut Jvm, ptr: u32) -> Result<()> {
    tracing::debug!("module_monitor_enter({ptr:#x})");

    let object = monitor_object(core, jvm, ptr).await?;
    match jvm.monitor_enter(&object).await {
        Ok(()) => Ok(()),
        Err(x) => Err(JvmSupport::to_wie_err(jvm, x).await),
    }
}

async fn monitor_exit(core: &mut ArmCore, jvm: &mut Jvm, ptr: u32) -> Result<()> {
    tracing::debug!("module_monitor_exit({ptr:#x})");

    release_monitor(core, jvm, ptr).await
}
