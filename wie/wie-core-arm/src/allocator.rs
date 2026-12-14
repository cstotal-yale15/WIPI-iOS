mod bucket;
mod list;

use alloc::vec::Vec;
use core::ops::Range;

use wie_util::Result;

use crate::{
    ArmCore,
    core::{HEAP_BASE, HEAP_SIZE},
};

use self::{
    bucket::{BUCKET_MAX, BucketAllocator},
    list::ListAllocator,
};

pub struct Allocator;

impl Allocator {
    pub fn init(core: &mut ArmCore) -> Result<()> {
        // The whole heap is memory, as on a handset: titles read past what they allocated (stale
        // pointers, the end of a buffer they overran) and saw zeros, and with only allocated pages
        // mapped LGT 리듬페스티발 and 라그나로크 바이올렛 faulted in MC_grpCreateImage.
        core.map(HEAP_BASE, HEAP_SIZE)?;

        ListAllocator::init(core, HEAP_BASE, HEAP_SIZE / 2)?;
        BucketAllocator::init(core, HEAP_BASE + HEAP_SIZE / 2, HEAP_SIZE / 2)?;

        Ok(())
    }

    pub fn alloc(core: &mut ArmCore, size: u32) -> Result<u32> {
        if size > BUCKET_MAX as _ {
            ListAllocator::alloc(core, HEAP_BASE, HEAP_SIZE / 2, size)
        } else {
            BucketAllocator::alloc(core, HEAP_BASE + HEAP_SIZE / 2, size)
        }
    }

    pub fn free(core: &mut ArmCore, address: u32, size: u32) -> Result<()> {
        if size > BUCKET_MAX as _ {
            ListAllocator::free(core, address)
        } else {
            BucketAllocator::free(core, HEAP_BASE + HEAP_SIZE / 2, address, size)
        }
    }

    /// Bytes the guest currently holds, over both halves of the heap. What a title is told when it
    /// asks the kernel how much memory is free is derived from this.
    pub fn used_size(core: &ArmCore) -> Result<u32> {
        Ok(ListAllocator::used_size(core, HEAP_BASE, HEAP_SIZE / 2)? + BucketAllocator::used_size(core, HEAP_BASE + HEAP_SIZE / 2)?)
    }

    /// Ranges of the heap the guest currently holds, in address order.
    pub fn used_ranges(core: &ArmCore) -> Result<Vec<Range<u32>>> {
        let mut ranges = ListAllocator::used_ranges(core, HEAP_BASE, HEAP_SIZE / 2)?;
        ranges.extend(BucketAllocator::used_ranges(core, HEAP_BASE + HEAP_SIZE / 2)?);

        Ok(ranges)
    }

    pub fn is_allocated(core: &ArmCore, address: u32, size: u32) -> Result<bool> {
        if size > BUCKET_MAX as _ {
            ListAllocator::is_allocated(core, HEAP_BASE, HEAP_SIZE / 2, address, size)
        } else {
            BucketAllocator::is_allocated(core, HEAP_BASE + HEAP_SIZE / 2, address, size)
        }
    }
}

#[cfg(test)]
mod tests {
    use wie_backend::GuestMemory;
    use wie_util::{Result, read_generic};

    use crate::{
        Allocator, ArmCore,
        core::{HEAP_BASE, HEAP_SIZE},
    };

    #[test]
    fn allocation_status_tracks_bucket_and_list_allocations() -> Result<()> {
        let mut core = ArmCore::new(wie_backend::Options::default())?;
        Allocator::init(&mut core)?;
        assert_eq!(
            read_generic::<u32, _>(&core, HEAP_BASE + HEAP_SIZE / 4)?,
            0,
            "untouched heap reads as zeros"
        );

        let bucket = Allocator::alloc(&mut core, 12)?;
        let list = Allocator::alloc(&mut core, 1024)?;
        assert!(Allocator::is_allocated(&core, bucket, 12)?);
        assert!(Allocator::is_allocated(&core, list, 1024)?);
        assert!(!Allocator::is_allocated(&core, bucket + 4, 12)?);
        assert_eq!(core.data_ranges()?, [list..list + 1024, bucket..bucket + 16]);

        Allocator::free(&mut core, bucket, 12)?;
        Allocator::free(&mut core, list, 1024)?;
        assert!(!Allocator::is_allocated(&core, bucket, 12)?);
        assert!(!Allocator::is_allocated(&core, list, 1024)?);
        assert!(core.data_ranges()?.is_empty());

        Ok(())
    }
}
