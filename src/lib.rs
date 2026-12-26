// SPDX-License-Identifier: GPL-2.0-or-later
//! Ways to hand out physical memory in 4 KiB pages. All of them implement [`PageAllocator`].
#![no_std]

pub mod bitmap;
mod bookkeeping;
pub mod buddy;
pub mod list;
pub mod memory_map;

use memory_map::MemoryMap;

pub const PAGE_SIZE: u64 = 4096;

/// Consecutive pages. Counted in pages, not bytes, so that a range that ends at 2^64 does not
/// overflow. The address of a page is its number times `PAGE_SIZE`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageRange {
    pub first: u64,
    pub count: u64,
}

impl PageRange {
    /// `None` if nothing is left. Page 0 is never handed out, because address 0 means "nothing".
    pub(crate) fn without_page_zero(self) -> Option<Self> {
        let skip = u64::from(self.first == 0);
        let count = self.count.checked_sub(skip)?;
        (count > 0).then_some(Self {
            first: self.first + skip,
            count,
        })
    }
}

/// Where physical memory is visible: virtual address = physical address + offset.
#[derive(Clone, Copy, Debug)]
pub struct DirectMap {
    pub offset: u64,
}

impl DirectMap {
    /// Wraps around at 2^64, so the offset can also be "negative".
    pub fn pointer(self, page: u64) -> *mut u8 {
        let address = page.wrapping_mul(PAGE_SIZE).wrapping_add(self.offset);
        core::ptr::with_exposed_provenance_mut(address as usize)
    }
}

/// No Usable range is large enough for the bookkeeping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StartError;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocError {
    /// No free run of this size and alignment was found.
    NoMemory,
    /// This method never serves this size or alignment, however much memory is free.
    NotSupported,
    /// The count is 0 or the alignment is not a power of two.
    BadRequest,
}

/// At least one of the pages is not handed out, or the method never hands out such a range.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FreeError;

/// Not a range of the map that may be added later, or already added.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddError;

/// Hands out pages and takes them back. After an error nothing has changed.
pub trait PageAllocator: Sized {
    /// Takes the memory for its own bookkeeping out of the Usable ranges, also for the ranges that
    /// may be added later. The map is not needed afterwards.
    ///
    /// # Safety
    /// The Usable ranges, and the others from the moment they are added, are mapped at `memory`,
    /// can be read and written, and are used by nobody else for as long as the allocator exists.
    unsafe fn start(map: &MemoryMap, memory: DirectMap) -> Result<Self, StartError>;

    /// Hands out `count` consecutive pages. The number of the first one is a multiple of `align`,
    /// which is a power of two. A method that rounds up returns more pages than asked for.
    fn alloc(&mut self, count: u64, align: u64) -> Result<PageRange, AllocError>;

    /// Takes back a range as `alloc` returned it.
    ///
    /// # Safety
    /// Nobody uses the pages any more.
    unsafe fn free(&mut self, pages: PageRange) -> Result<(), FreeError>;

    /// Adds a whole entry of the memory map: BootloaderReclaimable or AcpiReclaimable.
    ///
    /// # Safety
    /// Nobody uses the pages any more. The memory map itself lies in such a range.
    unsafe fn add(&mut self, pages: PageRange) -> Result<(), AddError>;

    fn free_pages(&self) -> u64;

    /// Free and handed out pages. Bookkeeping, page 0 and ranges not yet added are not in it.
    fn total_pages(&self) -> u64;

    fn bookkeeping_pages(&self) -> u64;
}
