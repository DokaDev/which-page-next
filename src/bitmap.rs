// SPDX-License-Identifier: GPL-2.0-or-later
//! One bit per page, the lowest free page first.
//!
//! The bits do not show which pages were handed out together. A free of a part of a range, or of
//! two neighbouring ranges at once, is accepted.

use crate::bookkeeping::{Bookkeeping, masks};
use crate::memory_map::MemoryMap;
use crate::{AddError, AllocError, DirectMap, FreeError, PageAllocator, PageRange, StartError};

pub struct Bitmap {
    book: Bookkeeping,
    /// No bit below this one is 1.
    lowest: u64,
}

impl Bitmap {
    /// Makes pages free that count as handed out.
    fn release(&mut self, bit: u64, count: u64) {
        self.book.set_free(bit, count);
        self.lowest = self.lowest.min(bit);
    }

    /// The first free bit at or after `bit`.
    fn next_free(&self, bit: u64) -> Option<u64> {
        let mut index = (bit / 64) as usize;
        let mut word = self.book.words.get(index)? & (u64::MAX << (bit % 64));
        while word == 0 {
            index += 1;
            word = *self.book.words.get(index)?;
        }
        Some(index as u64 * 64 + u64::from(word.trailing_zeros()))
    }

    /// The first of `count` bits from `bit` on that is not free.
    fn first_used(&self, bit: u64, count: u64) -> Option<u64> {
        masks(bit, count).find_map(|(index, mask)| {
            let used = !self.book.words.get(index).unwrap_or(&0) & mask;
            (used != 0).then(|| index as u64 * 64 + u64::from(used.trailing_zeros()))
        })
    }

    /// The page of a bit that is or was free.
    fn page_of(&self, bit: u64) -> u64 {
        let areas = &self.book.areas;
        let area = &areas[areas.partition_point(|area| area.bit <= bit) - 1];
        area.pages.first + (bit - area.bit)
    }
}

impl PageAllocator for Bitmap {
    unsafe fn start(map: &MemoryMap, memory: DirectMap) -> Result<Self, StartError> {
        // SAFETY: the same promise.
        let book = unsafe { Bookkeeping::start(map, memory, 1) }?;
        let mut bitmap = Self { book, lowest: 0 };
        for index in 0..bitmap.book.areas.len() {
            let area = bitmap.book.areas[index];
            if area.added {
                bitmap.release(area.bit, area.pages.count);
            }
        }
        Ok(bitmap)
    }

    fn alloc(&mut self, count: u64, align: u64) -> Result<PageRange, AllocError> {
        if count == 0 || !align.is_power_of_two() {
            return Err(AllocError::BadRequest);
        }
        if count > self.book.free {
            return Err(AllocError::NoMemory);
        }
        self.lowest = self.next_free(self.lowest).ok_or(AllocError::NoMemory)?;
        let mut run = self.lowest;
        // Each step looks at one run of free pages. If its first aligned page has too few free
        // pages after it, no other page of this run fits either, and the search goes on behind it.
        let (first, bit) = loop {
            let page = self.page_of(run);
            let first = page.next_multiple_of(align);
            let skip = first - page;
            match self.first_used(run, skip + count) {
                None => break (first, run + skip),
                Some(used) => run = self.next_free(used).ok_or(AllocError::NoMemory)?,
            }
        };
        self.book.hand_out(bit, count);
        if bit == self.lowest {
            self.lowest += count;
        }
        Ok(PageRange { first, count })
    }

    unsafe fn free(&mut self, pages: PageRange) -> Result<(), FreeError> {
        let bit = self.book.handed_out(pages)?;
        self.release(bit, pages.count);
        Ok(())
    }

    unsafe fn add(&mut self, pages: PageRange) -> Result<(), AddError> {
        let area = self.book.add(pages)?;
        self.release(area.bit, area.pages.count);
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
