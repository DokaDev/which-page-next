// SPDX-License-Identifier: GPL-2.0-or-later
//! The bitmap behind the limits of the other two methods. Shows that the trait and the model
//! accept a method that serves only single pages and one that rounds up.

use page_allocators::bitmap::Bitmap;
use page_allocators::memory_map::MemoryMap;
use page_allocators::{
    AddError, AllocError, DirectMap, FreeError, PageAllocator, PageRange, StartError,
};

use crate::on_every_map;

struct Limited<const ROUNDS_UP: bool>(Bitmap);

impl<const ROUNDS_UP: bool> PageAllocator for Limited<ROUNDS_UP> {
    unsafe fn start(map: &MemoryMap, memory: DirectMap) -> Result<Self, StartError> {
        // SAFETY: the same promise.
        unsafe { Bitmap::start(map, memory) }.map(Self)
    }

    fn alloc(&mut self, count: u64, align: u64) -> Result<PageRange, AllocError> {
        if count == 0 || !align.is_power_of_two() {
            return Err(AllocError::BadRequest);
        }
        if ROUNDS_UP {
            let size = count.max(align).checked_next_power_of_two();
            let size = size.ok_or(AllocError::NoMemory)?;
            return self.0.alloc(size, size);
        }
        if (count, align) != (1, 1) {
            return Err(AllocError::NotSupported);
        }
        self.0.alloc(1, 1)
    }

    unsafe fn free(&mut self, pages: PageRange) -> Result<(), FreeError> {
        // SAFETY: the same promise.
        unsafe { self.0.free(pages) }
    }

    unsafe fn add(&mut self, pages: PageRange) -> Result<(), AddError> {
        // SAFETY: the same promise.
        unsafe { self.0.add(pages) }
    }

    fn free_pages(&self) -> u64 {
        self.0.free_pages()
    }

    fn total_pages(&self) -> u64 {
        self.0.total_pages()
    }

    fn bookkeeping_pages(&self) -> u64 {
        self.0.bookkeeping_pages()
    }
}

#[test]
fn single_pages_only() {
    on_every_map::<Limited<false>>(|count, align| ((count, align) == (1, 1)).then_some((1, 1)));
}

#[test]
fn rounded_up() {
    on_every_map::<Limited<true>>(|count, align| {
        let size = count.max(align).next_power_of_two();
        Some((size, size))
    });
}
