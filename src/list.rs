// SPDX-License-Identifier: GPL-2.0-or-later
//! A list of the free pages, the page freed last first. Serves single pages only.
//!
//! The first 8 bytes of a free page hold the number of the next one, 0 at the end. Nothing else is
//! written to the pages.
//!
//! One bit per page says whether the page is free. Without it, a page that is freed twice could
//! only be noticed by walking the whole list.
//!
//! An alignment of more than one page is refused as well. The search for such a page would read
//! one page of memory per step, in the worst case all that are free.

use crate::bookkeeping::Bookkeeping;
use crate::memory_map::MemoryMap;
use crate::{AddError, AllocError, DirectMap, FreeError, PageAllocator, PageRange, StartError};

pub struct List {
    book: Bookkeeping,
    memory: DirectMap,
    /// The page that is handed out next, 0 if none is free.
    head: u64,
}

impl List {
    /// Makes pages free that count as handed out, and puts them at the front of the list, the
    /// lowest one first.
    fn release(&mut self, pages: PageRange, bit: u64) {
        self.book.set_free(bit, pages.count);
        for page in (pages.first..pages.first + pages.count).rev() {
            // SAFETY: the page is mapped, and while it is free only the allocator uses it.
            unsafe { self.memory.pointer(page).cast::<u64>().write(self.head) };
            self.head = page;
        }
    }
}

impl PageAllocator for List {
    unsafe fn start(map: &MemoryMap, memory: DirectMap) -> Result<Self, StartError> {
        // SAFETY: the same promise.
        let book = unsafe { Bookkeeping::start(map, memory, 1) }?;
        let mut list = Self {
            book,
            memory,
            head: 0,
        };
        // The lowest page of all comes first, as in the bitmap. Until the first free both hand out
        // the same pages, so a difference between them comes from the frees.
        for index in (0..list.book.areas.len()).rev() {
            let area = list.book.areas[index];
            if area.added {
                list.release(area.pages, area.bit);
            }
        }
        Ok(list)
    }

    fn alloc(&mut self, count: u64, align: u64) -> Result<PageRange, AllocError> {
        if count == 0 || !align.is_power_of_two() {
            return Err(AllocError::BadRequest);
        }
        if (count, align) != (1, 1) {
            return Err(AllocError::NotSupported);
        }
        if self.head == 0 {
            return Err(AllocError::NoMemory);
        }
        let first = self.head;
        let pages = PageRange { first, count };
        // The bit also protects the list. If somebody writes to a free page, the number in it can
        // name any page, also one that is in use.
        let bit = self.book.bit_of(pages);
        let bit = bit.filter(|bit| self.book.is_free(*bit));
        self.book
            .hand_out(bit.expect("a free page was overwritten"), 1);
        // SAFETY: `release` wrote the number when the page became free.
        self.head = unsafe { self.memory.pointer(first).cast::<u64>().read() };
        Ok(pages)
    }

    unsafe fn free(&mut self, pages: PageRange) -> Result<(), FreeError> {
        if pages.count != 1 {
            return Err(FreeError);
        }
        let bit = self.book.handed_out(pages)?;
        self.release(pages, bit);
        Ok(())
    }

    unsafe fn add(&mut self, pages: PageRange) -> Result<(), AddError> {
        let area = self.book.add(pages)?;
        self.release(area.pages, area.bit);
        Ok(())
    }

    fn free_pages(&self) -> u64 {
        self.book.free
    }

    fn total_pages(&self) -> u64 {
        self.book.total
    }

    fn bookkeeping_pages(&self) -> u64 {
        self.book.pages
    }
}
