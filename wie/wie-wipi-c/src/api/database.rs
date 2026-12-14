use alloc::{borrow::ToOwned, boxed::Box, str, string::String, vec, vec::Vec};
use core::mem::size_of;

use bytemuck::{Pod, Zeroable};

use wipi_types::wipic::WIPICWord;

use wie_backend::{Database, RecordId};
use wie_util::{Result, read_generic, read_null_terminated_string_bytes, write_generic};

use crate::context::WIPICContext;

/// Per-handle state for KTF's stream-style database API.
///
/// KTF's `stream_read` / `stream_write` slots behave like a record-scoped
/// `fread` / `fwrite` pair rather than the standard WIPI record-by-id API
/// — the same record id 1 is walked sequentially with implicit cursors.
/// The original interface field names (`read_record_single`,
/// `write_record_single`) were a pre-disassembly guess; the impl-side names
/// `stream_read` / `stream_write` reflect the verified semantics.
///
/// The handle, including its read/write cursors and the in-memory mirror
/// of record 1, lives entirely in emulated memory: the `DatabaseHandle`
/// struct sits at the pointer returned from `open_database`, and the
/// mirror itself is a separate guest-heap allocation referenced by
/// `buffer_ptr`. Every op reads the struct, mutates it, writes it back —
/// no host-side global state.
///
/// `select_record` with a non-zero recid is treated as a seek: KTF apps
/// use slot 4 to position the cursor at known byte offsets within the
/// single backing record, e.g. for multi-slot save files.
#[derive(Pod, Zeroable, Copy, Clone)]
#[repr(C)]
struct DatabaseHandle {
    magic: u32,
    /// The name the handle was opened under, null-terminated; file names are paths up to
    /// `MAX_FILE_NAME_LEN` bytes.
    name: [u8; MAX_FILE_NAME_LEN + 1],
    read_cursor: u32,
    write_cursor: u32,
    buffer_ptr: u32,
    buffer_len: u32,
    buffer_capacity: u32,
    /// The record size a KTF record database was opened with (table 5); 0 for a stream handle.
    record_size: u32,
}

const MIN_BUFFER_CAPACITY: u32 = 64;
// What MC_dbListDataBases reports as the storage still available, less what the app uses. A KTF
// handset had several megabytes; 이노티아연대기2 ships 2.1 MB of packaged data and refuses to start
// ("메모리에러") when the figure is below what it needs, so the budget is 4 MB (wfeature's too).
const KTF_DATABASE_STORAGE_LIMIT: u64 = 4 * 1024 * 1024;
// "MCDB" — sentinel at the start of the handle struct so we can distinguish
// a real DB handle pointer from an unrelated guest pointer (e.g. a C-string
// name pointer that KTF's slot 6 passes through the same SVC argument slot).
const DATABASE_HANDLE_MAGIC: u32 = 0x4D434442;
const MAX_NAME_LEN: usize = 31; // leave a byte for null terminator inside the 32-byte field
/// KTF's table 7 is a file API whose names are paths (리얼싸커2009 opens
/// `/recordStore/rms_KOR_RMS_DATA.sav`, 33 bytes); the reference implementation does not bound
/// them, so only something absurd is refused there.
const MAX_FILE_NAME_LEN: usize = 255;

pub async fn open_database(context: &mut dyn WIPICContext, ptr_name: WIPICWord, mode: i32, r#type: i32) -> Result<i32> {
    open_database_impl(context, ptr_name, mode, r#type, false).await
}

/// KTF's table-7 open is `MC_fsOpen(name, mode, perm)`: names are paths, what a name starts from
/// is a file the archive ships beside the jar (never a jar resource), and a missing name opened
/// for reading (mode 1) is M_E_NOENT, which is how a title finds out it is on its first launch.
/// 데몬헌터 checks `MC_dbExists`, still opens Config.dat in mode 1 and uses the handle unchecked:
/// its archive ships `P/Config.dat`, so that open is of a packaged file. 이노티아연대기2 opens
/// `i_pack.dat` in mode 1 before installing itself; a handle to an empty file there, instead of
/// the -12, had it parse a pack header of zeros and fault at address 0.
pub async fn open_database_ktf(context: &mut dyn WIPICContext, ptr_name: WIPICWord, mode: i32, r#type: i32) -> Result<i32> {
    open_database_impl(context, ptr_name, mode, r#type, true).await
}

async fn open_database_impl(context: &mut dyn WIPICContext, ptr_name: WIPICWord, mode: i32, r#type: i32, ktf_file_api: bool) -> Result<i32> {
    tracing::debug!("MC_dbOpenDataBase({ptr_name:#x}, {mode}, {type})");

    // Guest-provided C string — invalid UTF-8 must not bring down the
    // emulator. Treat it as a bad parameter and return -22, matching the
    // fail-soft behaviour of the other name-keyed entry points in this
    // file (`stat_by_name_ktf`, `exists_database_ktf`).
    let Ok(name) = String::from_utf8(read_null_terminated_string_bytes(context, ptr_name)?) else {
        tracing::warn!("MC_dbOpenDataBase: invalid utf8 name @ {ptr_name:#x}");
        return Ok(-22);
    };

    // Validate before any repository side effects. Mode 4 deletes record 1
    // up front, so a too-long name reaching that path would wipe data we
    // can't open a handle for anyway.
    let limit = if ktf_file_api { MAX_FILE_NAME_LEN } else { MAX_NAME_LEN };
    if name.len() > limit {
        tracing::warn!("MC_dbOpenDataBase: name {name:?} too long ({} > {limit})", name.len());
        return Ok(-22); // M_E_BADRECID — closest WIPI parameter-error idiom in this file
    }

    let packaged = if ktf_file_api {
        read_packaged_file_ktf(context, &name).await?
    } else {
        read_packaged_database(context, &name).await?
    };

    let system = context.system();
    let pid = system.pid().to_owned();
    let exists = system.platform().database_repository().exists(&name, &pid).await;

    if !exists && packaged.is_none() && mode == 1 {
        return Ok(-12); // M_E_NOENT
    }

    // Mode 4 (`MC_DB_CREATE`) wipes any prior contents up front unless the
    // DB is backed by a packaged resource. Other modes seed the per-handle
    // buffer with the existing record or packaged data so seek+overlay writes
    // preserve unrelated bytes (multi-slot saves at fixed byte offsets).
    let initial: Vec<u8> = if exists {
        let mut db = system.platform().database_repository().open(&name, &pid).await;
        if mode == 4 && packaged.is_none() {
            db.delete(1).await;
            Vec::new()
        } else if let Some(data) = db.get(1).await {
            data
        } else if let Some(data) = packaged {
            db.set(1, &data).await;
            data
        } else {
            Vec::new()
        }
    } else if let Some(data) = packaged {
        let mut db = system.platform().database_repository().open(&name, &pid).await;
        db.set(1, &data).await;
        data
    } else if mode != 1 {
        // Only a read-only open (1) cannot create: the file exists from the moment any other open
        // returns, so a stat or a second open made before the first write finds it.
        system.platform().database_repository().create(&name, &pid).await;
        Vec::new()
    } else {
        Vec::new()
    };

    let name_bytes = name.as_bytes();

    let mut handle = DatabaseHandle {
        magic: DATABASE_HANDLE_MAGIC,
        name: [0; MAX_FILE_NAME_LEN + 1],
        read_cursor: 0,
        write_cursor: 0,
        buffer_ptr: 0,
        buffer_len: 0,
        buffer_capacity: 0,
        record_size: 0,
    };
    handle.name[..name_bytes.len()].copy_from_slice(name_bytes);

    if !initial.is_empty() {
        let cap = (initial.len() as u32).max(MIN_BUFFER_CAPACITY);
        let buf_ptr = context.alloc_raw(cap)?;
        context.write_bytes(buf_ptr, &initial)?;
        handle.buffer_ptr = buf_ptr;
        handle.buffer_len = initial.len() as u32;
        handle.buffer_capacity = cap;
    }

    let ptr_handle = context.alloc_raw(size_of::<DatabaseHandle>() as _)?;
    write_generic(context, ptr_handle, handle)?;

    tracing::debug!("Created database handle {ptr_handle:#x} for {name}");

    Ok(ptr_handle as _)
}

pub async fn close_database(context: &mut dyn WIPICContext, db_id: i32) -> Result<i32> {
    tracing::debug!("MC_dbCloseDataBase({db_id:#x})");

    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };

    // The buffer was kept in sync with disk via write-through on every
    // `stream_write`, so close just frees the guest-heap allocations.
    if handle.buffer_ptr != 0 && handle.buffer_capacity > 0 {
        context.free_raw(handle.buffer_ptr, handle.buffer_capacity)?;
    }
    context.free_raw(db_id as _, size_of::<DatabaseHandle>() as _)?;

    Ok(0) // success
}

pub async fn list_record(context: &mut dyn WIPICContext, db_id: i32, buf_ptr: WIPICWord, buf_len: WIPICWord) -> Result<i32> {
    tracing::debug!("MC_dbListRecords({db_id:#x}, {buf_ptr:#x}, {buf_len})");

    let Some(db) = get_database_from_db_id(context, db_id).await? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };
    let ids = sorted(db.get_record_ids().await);

    let mut cursor = 0;
    for &id in &ids {
        write_generic(context, buf_ptr + cursor, id)?;
        cursor += size_of::<WIPICWord>() as u32;
    }

    Ok(ids.len() as _)
}

pub async fn get_number_of_records_ktf(context: &mut dyn WIPICContext, arg: i32) -> Result<i32> {
    tracing::debug!("MC_dbGetNumberOfRecords({arg:#x})");

    // KTF passes a database *name* here (데몬헌터 asks about "Patch"), not an
    // open handle; sniff the handle magic first so both shapes work.
    if let Ok(Some(handle)) = load_handle(context, arg) {
        return Ok(if handle.buffer_len > 0 { 1 } else { 0 });
    }

    let Ok(name) = String::from_utf8(read_null_terminated_string_bytes(context, arg as u32)?) else {
        return Ok(-22);
    };

    let count = {
        let system = context.system();
        let pid = system.pid().to_owned();
        if system.platform().database_repository().exists(&name, &pid).await {
            let db = system.platform().database_repository().open(&name, &pid).await;
            Some(db.get_record_ids().await.len() as i32)
        } else {
            None
        }
    };
    let count = match count {
        Some(count) => count,
        // A database only packaged in the archive holds its single record.
        None => {
            if read_packaged_file_ktf(context, &name).await?.is_some() {
                1
            } else {
                0
            }
        }
    };

    tracing::debug!("MC_dbGetNumberOfRecords({name:?}) -> {count}");
    Ok(count)
}

/// KTF's table-7 slot 11 is `MC_fsTotalSpace()` in the specification's `MC_fs*` order, a
/// no-argument getter beside `MC_fsAvailable` at 12: the storage the application owns. It was
/// read as a record-size query and answered -25, which 셔터-영혼의울림 took for a full disk
/// ("저장공간이 부족 합니다").
pub async fn total_space_ktf(_context: &mut dyn WIPICContext) -> Result<i32> {
    tracing::debug!("MC_fsTotalSpace()");

    Ok(KTF_DATABASE_STORAGE_LIMIT.min(i32::MAX as u64) as i32)
}

/// Returns the database storage available to a KTF application.
///
/// Although the standard interface names function ID 12 `MC_dbListDataBase`,
/// KTF titles use its no-argument return value as an available-storage byte count.
/// Known callers reject values below 0x100 and 0x1200 respectively.
pub async fn list_databases(context: &mut dyn WIPICContext) -> Result<i32> {
    let system = context.system();
    let pid = system.pid().to_owned();
    let usage = system.platform().database_repository().usage(&pid);
    let available = KTF_DATABASE_STORAGE_LIMIT.saturating_sub(usage).min(i32::MAX as u64) as i32;

    tracing::debug!("MC_dbListDataBase() = {available} (used={usage}, limit={KTF_DATABASE_STORAGE_LIMIT})");
    Ok(available)
}

/// `MC_dbListDataBases(buf, len)`: NUL-separated database names ending with an empty
/// name, returning the count. The repository cannot enumerate names yet, so the answer
/// is the empty list; OpenDatabase still finds existing databases by name.
pub async fn list_database_names(context: &mut dyn WIPICContext, ptr_buf: WIPICWord, len: i32) -> Result<i32> {
    tracing::debug!("MC_dbListDataBases({ptr_buf:#x}, {len})");

    if len < 2 {
        return Ok(-18); // M_E_SHORTBUF
    }
    context.write_bytes(ptr_buf, &[0, 0])?;

    Ok(0)
}

/// LGT's `MC_fsList(dir, buffer, size, access_level)` (0x19a) answers the immediate children of a
/// directory, NUL-terminated names ended by an empty one, 0 on success and M_E_SHORTBUF for a
/// buffer that cannot hold them (wfeature's reading of the one caller). 뮤직팩토리 lists its folder
/// of song folders at start and stopped at the unknown id. The store here cannot be walked yet, so
/// the listing is empty: what the title wrote is not listed back (open).
pub async fn fs_list_lgt(context: &mut dyn WIPICContext, ptr_dir: WIPICWord, ptr_buf: WIPICWord, len: i32, access_level: i32) -> Result<i32> {
    let dir = String::from_utf8_lossy(&read_null_terminated_string_bytes(context, ptr_dir)?).into_owned();
    tracing::warn!("partial MC_fsList({dir:?}, {ptr_buf:#x}, {len}, {access_level}): empty listing");

    if len < 1 {
        return Ok(-18); // M_E_SHORTBUF
    }
    context.write_bytes(ptr_buf, &[0])?;

    Ok(0)
}

pub async fn seek_record_single(context: &mut dyn WIPICContext, db_id: i32, offset: i32, origin: i32) -> Result<i32> {
    tracing::debug!("MC_dbSeekRecordSingle({db_id:#x}, {offset}, {origin})");

    let Some(mut handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };

    let base = match origin {
        0 => 0,
        1 => handle.read_cursor as i64,
        2 => handle.buffer_len as i64,
        _ => return Ok(-1),
    };
    let position = (base + offset as i64).clamp(0, handle.buffer_len as i64) as u32;
    handle.read_cursor = position;
    handle.write_cursor = position;
    write_generic(context, db_id as _, handle)?;

    Ok(position as i32)
}

/// LGT slot 0x195, `MC_fsFileAttribute(name, info, flag)`: a three-word `MH_FileInfo` with the
/// file's size in the third word, which titles allocate their read buffer with. A file that exists
/// answers even when nothing was written to it yet: 바이오크로니클 opens its saves read-write and
/// stats them at once, and an untouched info block left it reading a stack word as the size,
/// failing, and quitting with "데이터 저장 실패". A missing name is M_E_NOENT.
pub async fn file_attribute(context: &mut dyn WIPICContext, ptr_name: WIPICWord, info_ptr: WIPICWord, flag: WIPICWord) -> Result<i32> {
    tracing::debug!("MC_fsFileAttribute({ptr_name:#x}, {info_ptr:#x}, {flag})");

    let Ok(name) = String::from_utf8(read_null_terminated_string_bytes(context, ptr_name)?) else {
        return Ok(-22);
    };
    let system = context.system();
    let pid = system.pid().to_owned();

    let size = if system.platform().database_repository().exists(&name, &pid).await {
        let db = system.platform().database_repository().open(&name, &pid).await;
        db.get(1).await.map_or(0, |data| data.len() as u32)
    } else if let Some(data) = read_packaged_database(context, &name).await? {
        data.len() as u32
    } else {
        return Ok(-12); // M_E_NOENT
    };

    if info_ptr != 0 {
        write_generic(context, info_ptr, 1u32)?;
        write_generic(context, info_ptr + 4, 0u32)?;
        write_generic(context, info_ptr + 8, size)?;
    }

    Ok(0)
}

pub async fn exists_database(context: &mut dyn WIPICContext, ptr_name: WIPICWord, r#type: i32) -> Result<i32> {
    tracing::debug!("MC_dbExistsDataBase({ptr_name:#x}, {type})");

    let Ok(name) = String::from_utf8(read_null_terminated_string_bytes(context, ptr_name)?) else {
        return Ok(-22);
    };
    if read_packaged_database(context, &name).await?.is_some() {
        return Ok(0);
    }

    let system = context.system();
    let pid = system.pid().to_owned();
    if system.platform().database_repository().exists(&name, &pid).await {
        Ok(0)
    } else {
        Ok(-12) // M_E_NOENT
    }
}

pub async fn stream_write(context: &mut dyn WIPICContext, db_id: i32, buf_ptr: WIPICWord, buf_len: WIPICWord) -> Result<i32> {
    tracing::debug!("db.stream_write({db_id:#x}, {buf_ptr:#x}, {buf_len})");

    let Some(mut handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };

    // Cursor + len is guest-controlled, so guard the arithmetic. An
    // overflowed `new_end` would silently bypass the capacity check below
    // and let a write spill into unrelated guest memory.
    let Some(new_end) = handle.write_cursor.checked_add(buf_len) else {
        return Ok(-22); // M_E_BADRECID — closest "bad parameter" code
    };

    let old_len = handle.buffer_len;

    // Grow the guest-heap buffer if the next write would land past its
    // end. Doubling-on-demand starting from MIN_BUFFER_CAPACITY keeps the
    // realloc count amortized; alloc/free is a guest-side `WIPICContext`
    // primitive so we copy old bytes via host-side scratch.
    if new_end > handle.buffer_capacity {
        let Some(rounded) = new_end.checked_next_power_of_two() else {
            return Ok(-22);
        };
        let new_cap = rounded.max(MIN_BUFFER_CAPACITY);
        let new_ptr = context.alloc_raw(new_cap)?;
        if handle.buffer_len > 0 && handle.buffer_ptr != 0 {
            let mut old_data = vec![0u8; handle.buffer_len as usize];
            context.read_bytes(handle.buffer_ptr, &mut old_data)?;
            context.write_bytes(new_ptr, &old_data)?;
        }
        if handle.buffer_ptr != 0 && handle.buffer_capacity > 0 {
            context.free_raw(handle.buffer_ptr, handle.buffer_capacity)?;
        }
        handle.buffer_ptr = new_ptr;
        handle.buffer_capacity = new_cap;
    }

    // If the write_cursor was seeked past the prior end (e.g. via a slot 4
    // multi-slot save), the bytes between the old end and the cursor were
    // never initialised. `alloc_raw` doesn't guarantee zeroed memory and
    // the snapshot below is flushed straight to disk, so explicitly zero
    // the gap to avoid leaking heap residue into the save file. This must
    // run for `buf_len == 0` too: `new_end == write_cursor` still extends
    // `buffer_len`, so the gap would otherwise be snapshotted uninitialised.
    if handle.write_cursor > old_len {
        let gap_size = (handle.write_cursor - old_len) as usize;
        let zeros = vec![0u8; gap_size];
        context.write_bytes(handle.buffer_ptr + old_len, &zeros)?;
    }

    if buf_len > 0 {
        let mut buf = vec![0u8; buf_len as usize];
        context.read_bytes(buf_ptr, &mut buf)?;
        context.write_bytes(handle.buffer_ptr + handle.write_cursor, &buf)?;
    }

    handle.write_cursor = new_end;
    if new_end > handle.buffer_len {
        handle.buffer_len = new_end;
    }
    write_generic(context, db_id as _, handle)?;

    // Write-through to disk on every stream_write. Some titles tear down
    // the game without making a final `close_database` call after their
    // save sequence — relying on close as the only flush point loses all
    // the writes that landed since the session opened. Flushing eagerly
    // costs an extra small file write per call but keeps the on-disk state
    // consistent if the process exits or the title forgets to close.
    let mut snapshot = vec![0u8; handle.buffer_len as usize];
    if handle.buffer_ptr != 0 && handle.buffer_len > 0 {
        context.read_bytes(handle.buffer_ptr, &mut snapshot)?;
    }
    if let Some(mut db) = open_db_for_handle(context, &handle).await {
        db.set(1, &snapshot).await;
    }

    Ok(buf_len as _)
}

/// Standard WIPI `MC_dbDeleteRecord(handle, rec_id)` — delete a single
/// record by id from an open DB handle.
pub async fn delete_record(context: &mut dyn WIPICContext, db_id: i32, rec_id: i32) -> Result<i32> {
    tracing::debug!("MC_dbDeleteRecord({db_id:#x}, {rec_id})");

    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };
    let Some(mut db) = open_db_for_handle(context, &handle).await else {
        return Ok(-25);
    };
    let ok = db.delete(rec_id as u32).await;
    Ok(if ok { 0 } else { -22 })
}

/// KTF reuses slot 6 with two call shapes that share the same SVC signature:
///
///  - standard WIPI: `delete_record(handle, rec_id)`
///  - KTF custom:    `(name_ptr, type)` — deletes the database of that name
///
/// Both pass two ints, so we disambiguate by reading the magic field at
/// `a0`. A real handle starts with `DATABASE_HANDLE_MAGIC`; a name pointer
/// does not. 이노티아 연대기 overwrites a save by deleting it by name, checking
/// that it is gone and writing it anew; with the deletion ignored, the check
/// failed and the title reported an error for every save after the first.
pub async fn delete_record_ktf(context: &mut dyn WIPICContext, a0: i32, a1: i32) -> Result<i32> {
    if load_handle(context, a0)?.is_some() {
        return delete_record(context, a0, a1).await;
    }

    tracing::debug!("MC_dbDeleteRecord(name-keyed @ {a0:#x}, {a1}) -> delete database");
    delete_database(context, a0 as u32, a1).await
}

pub async fn delete_database(context: &mut dyn WIPICContext, ptr_name: WIPICWord, flags: i32) -> Result<i32> {
    tracing::debug!("MC_dbDeleteDataBase({ptr_name:#x}, {flags})");

    let Ok(name) = String::from_utf8(read_null_terminated_string_bytes(context, ptr_name)?) else {
        return Ok(-22);
    };
    let (deleted, remains) = {
        let system = context.system();
        let pid = system.pid().to_owned();
        let deleted = system.platform().database_repository().delete(&name, &pid).await;
        (deleted, system.platform().database_repository().exists(&name, &pid).await)
    };

    // The archive's copy would come back on the next open: remember that the title removed it.
    if read_packaged_database(context, &name).await?.is_some() {
        tracing::debug!("MC_dbDeleteDataBase: {name:?} is packaged, recording its removal");
        mark_removed(context, &name).await;
        return Ok(0);
    }

    if deleted || !remains {
        Ok(0)
    } else {
        Ok(-12) // M_E_NOENT
    }
}

pub async fn update_record(context: &mut dyn WIPICContext, db_id: i32, rec_id: i32, buf_ptr: WIPICWord, buf_len: WIPICWord) -> Result<i32> {
    tracing::debug!("MC_dbUpdateRecord({db_id:#x}, {rec_id}, {buf_ptr:#x}, {buf_len})");

    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };
    let Some(mut db) = open_db_for_handle(context, &handle).await else {
        return Ok(-25);
    };
    if rec_id < 0 {
        return Ok(-22);
    }
    let rec_id = rec_id as u32;
    if db.get(rec_id).await.is_none() {
        return Ok(-22);
    }

    let mut buf = vec![0; buf_len as usize];
    context.read_bytes(buf_ptr, &mut buf)?;

    if db.set(rec_id, &buf).await { Ok(0) } else { Ok(-22) }
}

pub async fn select_record(context: &mut dyn WIPICContext, db_id: i32, rec_id: i32, buf_ptr: WIPICWord, buf_len: WIPICWord) -> Result<i32> {
    tracing::debug!("MC_dbSelectRecord({db_id:#x}, {rec_id}, {buf_ptr:#x}, {buf_len})");

    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };
    let Some(db) = open_db_for_handle(context, &handle).await else {
        return Ok(-25);
    };
    if rec_id < 0 {
        return Ok(-22);
    }

    if let Some(data) = db.get(rec_id as u32).await {
        if buf_len < data.len() as u32 {
            return Ok(-18); // M_E_SHORTBUF
        }
        context.write_bytes(buf_ptr, &data)?;
        Ok(0)
    } else {
        Ok(-22)
    }
}

pub async fn stream_read(context: &mut dyn WIPICContext, db_id: i32, buf_ptr: WIPICWord, buf_len: WIPICWord) -> Result<i32> {
    tracing::debug!("db.stream_read({db_id:#x}, {buf_ptr:#x}, {buf_len})");

    let Some(mut handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };

    if handle.read_cursor >= handle.buffer_len {
        // Don't touch buf — caller may have passed a sentinel (NULL) that
        // we shouldn't write to. Some titles do this past EOF.
        return Ok(-23); // M_E_EOF
    }

    let take = core::cmp::min(buf_len, handle.buffer_len - handle.read_cursor);
    if take == 0 {
        return Ok(0);
    }

    // Copy from the guest-heap buffer into the caller's destination via
    // host-side scratch; `WIPICContext` doesn't expose an in-guest memmove.
    let mut data = vec![0u8; take as usize];
    context.read_bytes(handle.buffer_ptr + handle.read_cursor, &mut data)?;
    context.write_bytes(buf_ptr, &data)?;

    handle.read_cursor += take;
    write_generic(context, db_id as _, handle)?;

    Ok(take as _)
}

/// KTF slot 4 is a seek on the stream, `(handle, offset, whence)` with the C `SEEK_SET`/`SEEK_CUR`/
/// `SEEK_END` values, and it returns the resulting position. Titles measure a database with
/// `seek(h, 0, 2) - seek(h, 0, 0)` (이노티아 연대기 decides from that whether its downloaded data
/// is present; with 0 it asks to download again) and position multi-slot saves with
/// `seek(h, slot_offset, 0)`.
pub async fn select_record_ktf(context: &mut dyn WIPICContext, db_id: i32, offset: i32, whence: WIPICWord, _unused: WIPICWord) -> Result<i32> {
    tracing::debug!("MC_dbSeek({db_id:#x}, {offset}, {whence})");

    seek_record_single(context, db_id, offset, whence as i32).await
}

/// KTF slot 15 reports the stream position, `tell(handle)`: 영웅서기3 opens a save, seeks to
/// its end, asks this, and seeks back to the start, keeping the answer as the save's size.
/// KTF's table 5 is the record database of the specification's `MC_db*` section, opened as
/// `(name, record_size, create)`: a numbered set of records addressed by id, unlike the
/// stream-style file API of table 7 above. Without `create` a missing database is M_E_NOENT.
pub async fn open_record_database_ktf(context: &mut dyn WIPICContext, ptr_name: WIPICWord, record_size: i32, create: i32) -> Result<i32> {
    tracing::debug!("MC_dbOpenDataBase({ptr_name:#x}, {record_size}, {create}) [record database]");

    let Ok(name) = String::from_utf8(read_null_terminated_string_bytes(context, ptr_name)?) else {
        return Ok(-22);
    };
    if name.len() > MAX_NAME_LEN {
        return Ok(-22);
    }

    let system = context.system();
    let pid = system.pid().to_owned();
    if !system.platform().database_repository().exists(&name, &pid).await {
        if create == 0 {
            return Ok(-12); // M_E_NOENT
        }
        system.platform().database_repository().create(&name, &pid).await;
    }

    let mut handle = DatabaseHandle {
        magic: DATABASE_HANDLE_MAGIC,
        name: [0; MAX_FILE_NAME_LEN + 1],
        read_cursor: 0,
        write_cursor: 0,
        buffer_ptr: 0,
        buffer_len: 0,
        buffer_capacity: 0,
        record_size: record_size.max(0) as u32,
    };
    handle.name[..name.len()].copy_from_slice(name.as_bytes());

    let ptr_handle = context.alloc_raw(size_of::<DatabaseHandle>() as _)?;
    write_generic(context, ptr_handle, handle)?;

    Ok(ptr_handle as _)
}

pub async fn insert_record(context: &mut dyn WIPICContext, db_id: i32, buf_ptr: WIPICWord, buf_len: WIPICWord) -> Result<i32> {
    tracing::debug!("MC_dbInsertRecord({db_id:#x}, {buf_ptr:#x}, {buf_len})");

    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };
    let Some(mut db) = open_db_for_handle(context, &handle).await else {
        return Ok(-25);
    };

    let mut buf = vec![0; buf_len as usize];
    context.read_bytes(buf_ptr, &mut buf)?;

    Ok(db.add(&buf).await as i32)
}

pub async fn get_number_of_records(context: &mut dyn WIPICContext, db_id: i32) -> Result<i32> {
    tracing::debug!("MC_dbGetNumberOfRecords({db_id:#x})");

    let Some(db) = get_database_from_db_id(context, db_id).await? else {
        return Ok(-25);
    };

    Ok(db.get_record_ids().await.len() as i32)
}

/// The size a record database was opened with; a handle opened without one answers its first
/// record's length.
pub async fn get_record_size(context: &mut dyn WIPICContext, db_id: i32) -> Result<i32> {
    tracing::debug!("MC_dbGetRecordSize({db_id:#x})");

    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(-25);
    };
    if handle.record_size != 0 {
        return Ok(handle.record_size as i32);
    }
    let Some(db) = open_db_for_handle(context, &handle).await else {
        return Ok(-25);
    };
    let first = sorted(db.get_record_ids().await).into_iter().next();
    Ok(match first {
        Some(id) => db.get(id).await.map(|data| data.len() as i32).unwrap_or(0),
        None => 0,
    })
}

/// KTF's table-7 slot 7 is `MC_fsRename(old, new, mode)` in the specification's `MC_fs*` order
/// (open, read, write, close, seek, attribute, remove, rename, mkdir, …). 리얼싸커2009 renames a
/// name it built on its stack to a packaged one while installing its data. A caller that hands a
/// handle in the first slot instead is listing records, which is what the slot used to mean here.
pub async fn rename_or_list_ktf(context: &mut dyn WIPICContext, a0: WIPICWord, a1: WIPICWord, a2: WIPICWord) -> Result<i32> {
    if load_handle(context, a0 as i32)?.is_some() {
        return list_record(context, a0 as i32, a1, a2).await;
    }

    let (Ok(old), Ok(new)) = (
        String::from_utf8(read_null_terminated_string_bytes(context, a0)?),
        String::from_utf8(read_null_terminated_string_bytes(context, a1)?),
    ) else {
        return Ok(-22);
    };
    tracing::debug!("MC_fsRename({old}, {new}, {a2})");
    if old.len() > MAX_FILE_NAME_LEN || new.len() > MAX_FILE_NAME_LEN {
        return Ok(-22);
    }

    let system = context.system();
    let pid = system.pid().to_owned();
    if !system.platform().database_repository().exists(&old, &pid).await {
        return Ok(-12); // M_E_NOENT
    }

    let source = system.platform().database_repository().open(&old, &pid).await;
    system.platform().database_repository().create(&new, &pid).await;
    let mut target = system.platform().database_repository().open(&new, &pid).await;
    for id in target.get_record_ids().await {
        target.delete(id).await;
    }
    // Files are read back by record id (`get(1)`), so the copy keeps the source's ids.
    for id in source.get_record_ids().await {
        if let Some(data) = source.get(id).await {
            target.set(id, &data).await;
        }
    }
    drop((source, target));
    system.platform().database_repository().delete(&old, &pid).await;

    Ok(0)
}

/// KTF's table-7 slot 8 is `MC_fsMkDir(name)`. The store is flat, so a directory is an empty entry
/// named with a trailing slash, kept only so that asking about the path afterwards finds it:
/// 리얼싸커2009 makes `/shared`, stats it, and quits when it is not there.
pub async fn make_directory_ktf(context: &mut dyn WIPICContext, ptr_name: WIPICWord) -> Result<i32> {
    let name = String::from_utf8_lossy(&read_null_terminated_string_bytes(context, ptr_name)?).into_owned();
    tracing::debug!("MC_fsMkDir({name})");

    let system = context.system();
    let pid = system.pid().to_owned();
    system.platform().database_repository().create(&directory_marker(&name), &pid).await;

    Ok(0)
}

fn directory_marker(name: &str) -> String {
    alloc::format!("{}/", name.trim_end_matches('/'))
}

pub async fn tell_ktf(context: &mut dyn WIPICContext, db_id: i32) -> Result<i32> {
    tracing::debug!("MC_dbTell({db_id:#x})");

    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(-25); // M_E_INVALIDHANDLE
    };

    Ok(handle.read_cursor as i32)
}

/// Slot 5 — KTF custom `db_stat_by_name`. From observed call shape:
///
/// ```text
/// int32 v2[3];
/// ret = slot5(name_ptr, &v2, mode, fn_self_ptr);
/// if (ret == 0 && v2[2] > 0xC7) "valid save";
/// ```
///
/// Takes a name plus a 12-byte (3-int) output struct, and returns 0 when
/// the DB exists with a non-trivial payload. The third int is treated as a
/// size threshold (must exceed 199 bytes). We fill the struct with
/// `{0, 0, record_size}` and return 0 on hit, -22 on miss.
pub async fn stat_by_name_ktf(context: &mut dyn WIPICContext, name_ptr: WIPICWord, out_buf: WIPICWord, mode: i32, _arg3: i32) -> Result<i32> {
    let name = match read_null_terminated_string_bytes(context, name_ptr) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => return Ok(-22),
        },
        Err(_) => return Ok(-22),
    };

    let record_size = {
        let system = context.system();
        let pid = system.pid().to_owned();
        if system.platform().database_repository().exists(&name, &pid).await {
            // Pull record 1's size as the "valid save" indicator the game checks
            // against 0xC7 in v2[2].
            let db = system.platform().database_repository().open(&name, &pid).await;
            Some(db.get(1).await.map(|x| x.len() as u32).unwrap_or(0))
        } else {
            None
        }
    };
    let record_size = match record_size {
        Some(size) => size,
        None => match read_packaged_file_ktf(context, &name).await? {
            // A database only packaged in the archive (P/<name>) also exists.
            Some(data) => data.len() as u32,
            // So does a directory MC_fsMkDir made, holding nothing.
            None if {
                let system = context.system();
                let pid = system.pid().to_owned();
                system.platform().database_repository().exists(&directory_marker(&name), &pid).await
            } =>
            {
                0
            }
            None => {
                tracing::debug!("db.stat_by_name({name:?}, mode={mode}) -> -22 (not found)");
                return Ok(-22);
            }
        },
    };

    if out_buf != 0 {
        write_generic(context, out_buf, 0u32)?;
        write_generic(context, out_buf + 4, 0u32)?;
        write_generic(context, out_buf + 8, record_size)?;
    }

    tracing::debug!("db.stat_by_name({name:?}, mode={mode}) -> 0 (size={record_size})");
    Ok(0)
}

/// KTF custom slot 16 — `MC_dbExists(name)`. Observed call shape across
/// multiple titles is `(name_ptr, 1, size_hint_or_zero, callback_garbage)`.
/// Titles call it before deciding whether to take the load or fresh-init
/// path. Returning 1 unconditionally makes them try to load nonexistent
/// state on first run and trip later, so we read the C string at `a0` and
/// answer based on the real persisted state.
pub async fn exists_database_ktf(context: &mut dyn WIPICContext, name_ptr: WIPICWord, out_ptr: WIPICWord, _arg2: i32) -> Result<i32> {
    let name = match read_null_terminated_string_bytes(context, name_ptr) {
        Ok(bytes) => match String::from_utf8(bytes) {
            Ok(s) => s,
            Err(_) => {
                tracing::warn!("MC_dbExists invalid utf8 name @ {name_ptr:#x}, defaulting to 0");
                return Ok(0);
            }
        },
        Err(_) => {
            tracing::warn!("MC_dbExists unreadable name @ {name_ptr:#x}, defaulting to 0");
            return Ok(0);
        }
    };

    let size = {
        let system = context.system();
        let pid = system.pid().to_owned();
        if system.platform().database_repository().exists(&name, &pid).await {
            let db = system.platform().database_repository().open(&name, &pid).await;
            Some(db.get(1).await.map(|x| x.len() as u32).unwrap_or(0))
        } else {
            None
        }
    };
    let size = match size {
        Some(size) => Some(size),
        // A database only packaged in the archive (P/<name>) also "exists".
        None => read_packaged_file_ktf(context, &name).await?.map(|data| data.len() as u32),
    };

    // 데몬헌터 passes an out pointer here and reads word 2 back as the record
    // size (it allocates a buffer of that size without checking our return
    // value), matching the stat_by_name layout below. Not every call site
    // passes a pointer though — boot-time callers put small flag values in this
    // argument — so only fill it when it plausibly points at guest memory, and
    // treat a failed write as "not an out pointer" rather than an error.
    if let Some(size) = size
        && out_ptr >= 0x1000
        && out_ptr.is_multiple_of(4)
    {
        let filled = write_generic(context, out_ptr, 0u32)
            .and_then(|()| write_generic(context, out_ptr + 4, 0u32))
            .and_then(|()| write_generic(context, out_ptr + 8, size));
        if filled.is_err() {
            tracing::debug!("MC_dbExists: out arg {out_ptr:#x} not writable; skipping info fill");
        }
    }

    // KTF returns the WIPI-standard success/error here (0 = exists, -12 =
    // missing), not a boolean: 데몬헌터 compares against 0 to decide whether its
    // FirstRun marker exists, and the old 1-for-exists guess made it loop on
    // the "restart the app" screen forever.
    let result = if size.is_some() { 0 } else { -12 };
    tracing::debug!("MC_dbExists({name:?}) -> {result} (size={size:?})");
    Ok(result)
}

/// Read a `DatabaseHandle` from guest memory if `db_id` looks like one.
///
/// Returns `Ok(None)` for any pointer that's obviously not a handle —
/// out-of-range, missing the magic sentinel — so callers can return
/// `M_E_INVALIDHANDLE` instead of panicking on garbage input.
fn load_handle(context: &mut dyn WIPICContext, db_id: i32) -> Result<Option<DatabaseHandle>> {
    if db_id < 0x10000 {
        return Ok(None);
    }
    let handle: DatabaseHandle = read_generic(context, db_id as _)?;
    if handle.magic != DATABASE_HANDLE_MAGIC {
        return Ok(None);
    }
    Ok(Some(handle))
}

// Record ids in ascending order, the order they were added in. Repositories list them in storage order (a directory
// read on the CLI and mobile hosts), and titles index the list: 컴투스포춘골프3D takes its n-th entry as record n + 1.
fn sorted(mut ids: Vec<RecordId>) -> Vec<RecordId> {
    ids.sort_unstable();
    ids
}

async fn open_db_for_handle(context: &mut dyn WIPICContext, handle: &DatabaseHandle) -> Option<Box<dyn Database>> {
    let name_length = handle.name.iter().position(|&c| c == 0).unwrap_or(handle.name.len());
    let db_name = str::from_utf8(&handle.name[..name_length]).ok()?;

    let system = context.system();
    let pid = system.pid().to_owned();

    Some(system.platform().database_repository().open(db_name, &pid).await)
}

async fn get_database_from_db_id(context: &mut dyn WIPICContext, db_id: i32) -> Result<Option<Box<dyn Database>>> {
    let Some(handle) = load_handle(context, db_id)? else {
        return Ok(None);
    };
    Ok(open_db_for_handle(context, &handle).await)
}

/// What the WIPI record database API starts a name from: a jar resource of that name, or a file
/// the archive ships beside the jar.
/// Database holding, one per line, the names of packaged databases and files the title deleted.
///
/// A database or file that only exists in the archive (a jar resource, or `P/<name>`) is seeded
/// into the store on first open. Once the title deletes it, the seed must not come back on the
/// next run: 이노티아연대기2 ships the handset's own `cert.c2s`, finds it sealed to another
/// subscriber, deletes it and exits with "인증오류 3001", and only without the file does the next
/// run offer "인증서 받기" and continue offline. With the deletion forgotten every run was the
/// first. The ledger lives in the repository, so clearing a title's data clears it too.
const REMOVED_LEDGER: &str = ".wie-removed";

async fn removed_names(context: &mut dyn WIPICContext) -> Vec<String> {
    let system = context.system();
    let pid = system.pid().to_owned();
    if !system.platform().database_repository().exists(REMOVED_LEDGER, &pid).await {
        return Vec::new();
    }
    let ledger = system.platform().database_repository().open(REMOVED_LEDGER, &pid).await;
    let Some(data) = ledger.get(1).await else {
        return Vec::new();
    };

    String::from_utf8_lossy(&data)
        .lines()
        .filter(|x| !x.is_empty())
        .map(String::from)
        .collect()
}

async fn is_removed(context: &mut dyn WIPICContext, name: &str) -> bool {
    removed_names(context).await.iter().any(|x| x == name)
}

async fn mark_removed(context: &mut dyn WIPICContext, name: &str) {
    let mut names = removed_names(context).await;
    if names.iter().any(|x| x == name) {
        return;
    }
    names.push(name.to_owned());

    let system = context.system();
    let pid = system.pid().to_owned();
    let mut ledger = system.platform().database_repository().open(REMOVED_LEDGER, &pid).await;
    ledger.set(1, names.join("\n").as_bytes()).await;
}

async fn read_packaged_database(context: &mut dyn WIPICContext, name: &str) -> Result<Option<Vec<u8>>> {
    if is_removed(context, name).await {
        return Ok(None);
    }
    if context.get_resource_size(name).await?.is_some() {
        return Ok(Some(context.read_resource(name).await?));
    }

    read_packaged_file_ktf(context, name).await
}

/// What KTF's file API (table 7) starts a name from: archives ship preloaded files as `P/<name>`,
/// mounted on the virtual filesystem with the prefix trimmed (데몬헌터 stats and opens its bundled
/// Config.dat this way). A jar resource of the same name is not a file: 이노티아연대기2 installs
/// itself by reading each `*.dat` resource, inflating it and writing the result to a file of the
/// same name after a seek to the end, so a file seeded with the resource's bytes came out as the
/// compressed copy with the inflated one appended, and the title sat on its install bar.
async fn read_packaged_file_ktf(context: &mut dyn WIPICContext, name: &str) -> Result<Option<Vec<u8>>> {
    if is_removed(context, name).await {
        return Ok(None);
    }
    let filesystem = context.system().filesystem();
    if filesystem.exists(name).await {
        let mut data = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let Some(read) = filesystem.read(name, data.len(), buf.len(), &mut buf).await else {
                break;
            };
            if read == 0 {
                break;
            }
            data.extend_from_slice(&buf[..read]);
            if read < buf.len() {
                break;
            }
        }
        return Ok(Some(data));
    }

    Ok(None)
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;

    use test_utils::TestPlatform;
    use wie_backend::{DefaultTaskRunner, System};
    use wie_util::{ByteRead, ByteWrite};

    use crate::context::test::TestContext;

    use super::{
        KTF_DATABASE_STORAGE_LIMIT, delete_database, delete_record_ktf, exists_database, file_attribute, list_databases, open_database,
        select_record, select_record_ktf, stream_read, stream_write, tell_ktf, update_record,
    };

    #[futures_test::test]
    async fn ktf_seek_tell_and_delete_by_name() {
        let mut context = database_test_context();
        let db_id = open_test_database(&mut context).await;
        context.write_bytes(0x2000, &[7; 320]).unwrap();
        assert_eq!(stream_write(&mut context, db_id, 0x2000, 320).await.unwrap(), 320);

        // a title measures a database as seek(end) - seek(start), and asks the position in between
        assert_eq!(select_record_ktf(&mut context, db_id, 0, 0, 0).await.unwrap(), 0);
        assert_eq!(select_record_ktf(&mut context, db_id, 0, 2, 0).await.unwrap(), 320);
        assert_eq!(tell_ktf(&mut context, db_id).await.unwrap(), 320);
        assert_eq!(select_record_ktf(&mut context, db_id, -44, 2, 0).await.unwrap(), 276);
        assert_eq!(select_record_ktf(&mut context, db_id, 0, 0, 0).await.unwrap(), 0);

        // slot 6 given a name instead of a handle deletes that database
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), 0);
        assert_eq!(delete_record_ktf(&mut context, 0x1000, 1).await.unwrap(), 0);
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), -12);
    }

    #[futures_test::test]
    async fn ktf_available_database_storage_tracks_app_usage() {
        let mut context = database_test_context();
        assert_eq!(list_databases(&mut context).await.unwrap(), KTF_DATABASE_STORAGE_LIMIT as i32);

        let db_id = open_test_database(&mut context).await;
        context.write_bytes(0x2000, &[1, 2, 3, 4]).unwrap();
        assert_eq!(stream_write(&mut context, db_id, 0x2000, 4).await.unwrap(), 4);

        assert_eq!(list_databases(&mut context).await.unwrap(), KTF_DATABASE_STORAGE_LIMIT as i32 - 4);
    }

    #[futures_test::test]
    async fn lgt_exists_database_reports_missing_and_existing_database() {
        let mut context = database_test_context();
        context.write_bytes(0x1000, b"records\0").unwrap();

        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), -12);
        let db_id = open_database(&mut context, 0x1000, 0, 0).await.unwrap();
        context.write_bytes(0x2000, &[1]).unwrap();
        assert_eq!(stream_write(&mut context, db_id, 0x2000, 1).await.unwrap(), 1);
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), 0);
    }

    #[futures_test::test]
    async fn lgt_create_mode_materializes_empty_database() {
        let mut context = database_test_context();
        context.write_bytes(0x1000, b"records\0").unwrap();

        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), -12);
        let db_id = open_database(&mut context, 0x1000, 4, 0).await.unwrap();
        assert!(db_id > 0);
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), 0);
    }

    #[futures_test::test]
    async fn lgt_update_and_select_record_use_standard_record_ids() {
        let mut context = database_test_context();
        let db_id = open_test_database(&mut context).await;
        context.write_bytes(0x2000, &[1, 2, 3]).unwrap();
        assert_eq!(stream_write(&mut context, db_id, 0x2000, 3).await.unwrap(), 3);
        context.write_bytes(0x2010, &[4, 5]).unwrap();

        assert_eq!(update_record(&mut context, db_id, 1, 0x2010, 2).await.unwrap(), 0);
        assert_eq!(select_record(&mut context, db_id, 1, 0x2100, 2).await.unwrap(), 0);

        let mut data = [0; 2];
        context.read_bytes(0x2100, &mut data).unwrap();
        assert_eq!(data, [4, 5]);
    }

    #[futures_test::test]
    async fn lgt_file_attribute_and_delete_database_use_database_name() {
        let mut context = database_test_context();
        let db_id = open_test_database(&mut context).await;
        context.write_bytes(0x2000, &[1, 2, 3, 4]).unwrap();
        assert_eq!(stream_write(&mut context, db_id, 0x2000, 4).await.unwrap(), 4);

        assert_eq!(file_attribute(&mut context, 0x1000, 0x2100, 1).await.unwrap(), 0);
        let mut entry = [0; 12];
        context.read_bytes(0x2100, &mut entry).unwrap();
        assert_eq!(u32::from_le_bytes(entry[0..4].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(entry[8..12].try_into().unwrap()), 4);

        assert_eq!(delete_database(&mut context, 0x1000, 1).await.unwrap(), 0);
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), -12);
    }

    #[futures_test::test]
    async fn lgt_read_write_open_creates_the_file_its_attribute_reports() {
        let mut context = database_test_context();
        context.write_bytes(0x1000, b"SAVsetup\0").unwrap();
        context.write_bytes(0x2100, &[0xee; 12]).unwrap();

        assert_eq!(file_attribute(&mut context, 0x1000, 0x2100, 1).await.unwrap(), -12);
        assert!(open_database(&mut context, 0x1000, 8, 1).await.unwrap() > 0);
        assert_eq!(file_attribute(&mut context, 0x1000, 0x2100, 1).await.unwrap(), 0);
        let mut info = [0; 12];
        context.read_bytes(0x2100, &mut info).unwrap();
        assert_eq!(u32::from_le_bytes(info[8..12].try_into().unwrap()), 0);
    }

    #[futures_test::test]
    async fn lgt_open_database_materializes_packaged_database() {
        let mut context = database_test_context().with_resource("kickass", b"seed-data");
        context.write_bytes(0x1000, b"kickass\0").unwrap();

        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), 0);
        let db_id = open_database(&mut context, 0x1000, 1, 0).await.unwrap();
        assert!(db_id > 0);
        assert_eq!(stream_read(&mut context, db_id, 0x2000, 9).await.unwrap(), 9);

        let mut data = [0; 9];
        context.read_bytes(0x2000, &mut data).unwrap();
        assert_eq!(&data, b"seed-data");
    }

    #[futures_test::test]
    async fn deleted_packaged_database_stays_deleted() {
        let mut context = database_test_context().with_resource("cert.c2s", b"sealed");
        context.write_bytes(0x1000, b"cert.c2s\0").unwrap();

        // never opened, but packaged: deleting it succeeds and it is gone for good
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), 0);
        assert_eq!(delete_database(&mut context, 0x1000, 1).await.unwrap(), 0);
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), -12);
        assert_eq!(open_database(&mut context, 0x1000, 1, 0).await.unwrap(), -12);

        // the title may write a new one, which is then its own
        let db_id = open_database(&mut context, 0x1000, 4, 0).await.unwrap();
        assert!(db_id > 0);
        context.write_bytes(0x2000, b"mine").unwrap();
        assert_eq!(stream_write(&mut context, db_id, 0x2000, 4).await.unwrap(), 4);
        assert_eq!(exists_database(&mut context, 0x1000, 1).await.unwrap(), 0);
    }

    fn database_test_context() -> TestContext {
        let system = System::new(Box::new(TestPlatform::new()), "test-pid", "test-aid", DefaultTaskRunner);
        TestContext::with_system(system)
    }

    async fn open_test_database(context: &mut TestContext) -> i32 {
        context.write_bytes(0x1000, b"records\0").unwrap();
        open_database(context, 0x1000, 0, 0).await.unwrap()
    }
}
