// SPDX-License-Identifier: GPL-2.0-or-later
//! One bit per page, the lowest free page first.
//!
//! Holes get no bits. One bitmap from address 0 to the last page would be simpler, but its size
//! would depend on the highest address: 32 KiB for each GiB of hole, 512 TiB for a range that ends
//! at 2^64. The price is a table of areas and a search in it for each request.
//!
//! Ranges that can be added later get their bits at the start, so adding one needs no memory.
//!
//! The bits do not show which pages were handed out together. A free of a part of a range, or of
//! two neighbouring ranges at once, is accepted.

use core::slice;

use crate::memory_map::{MemoryMap, RegionKind};
use crate::{
    AddError, AllocError, DirectMap, FreeError, PAGE_SIZE, PageAllocator, PageRange, StartError,
};

/// An entry of the memory map that is Usable or can be added later.
#[derive(Clone, Copy)]
struct Area {
    pages: PageRange,
    /// Bit of the first page.
    bit: u64,
    added: bool,
}

/// The areas of a map in address order. Areas that touch have their bits next to each other, so a
/// run of pages can cross from one to the next. Between others there is one bit that stays 0.
fn areas(map: &MemoryMap) -> impl Iterator<Item = Area> {
    let mut end_page = 0;
    let mut next_bit = 0;
    map.regions().filter_map(move |region| {
        let added = match region.kind {
            RegionKind::Usable => true,
            RegionKind::BootloaderReclaimable | RegionKind::AcpiReclaimable => false,
            _ => return None,
        };
        let pages = region.pages().without_page_zero()?;
        let bit = next_bit - u64::from(pages.first == end_page);
        end_page = pages.first + pages.count;
        next_bit = bit + pages.count + 1;
        Some(Area { pages, bit, added })
    })
}

/// The words that hold `count` bits from `bit` on, each with a mask of these bits. `count` is at
/// least 1.
fn masks(bit: u64, count: u64) -> impl Iterator<Item = (usize, u64)> {
    let end = bit + count;
    (bit / 64..end.div_ceil(64)).map(move |word| {
        let from = bit.max(word * 64);
        let len = end.min(word * 64 + 64) - from;
        (word as usize, u64::MAX >> (64 - len) << (from % 64))
    })
}

pub struct Bitmap {
    /// 1 = free. Bits that belong to no page stay 0.
    words: &'static mut [u64],
    /// In address order, without the pages of the bookkeeping.
    areas: &'static mut [Area],
    /// No bit below this one is 1.
    lowest: u64,
    free: u64,
    total: u64,
    bookkeeping: u64,
}

impl Bitmap {
    /// The first free bit at or after `bit`.
    fn next_free(&self, bit: u64) -> Option<u64> {
        let mut index = (bit / 64) as usize;
        let mut word = self.words.get(index)? & (u64::MAX << (bit % 64));
        while word == 0 {
            index += 1;
            word = *self.words.get(index)?;
        }
        Some(index as u64 * 64 + u64::from(word.trailing_zeros()))
    }

    /// The first of `count` bits from `bit` on that is not free.
    fn first_used(&self, bit: u64, count: u64) -> Option<u64> {
        masks(bit, count).find_map(|(index, mask)| {
            let used = !self.words.get(index).unwrap_or(&0) & mask;
            (used != 0).then(|| index as u64 * 64 + u64::from(used.trailing_zeros()))
        })
    }

    /// The page of a bit that is or was free.
    fn page_of(&self, bit: u64) -> u64 {
        let area = &self.areas[self.areas.partition_point(|area| area.bit <= bit) - 1];
        area.pages.first + (bit - area.bit)
    }

    /// The bit of the first page, if all the pages are in areas that were added.
    fn bit_of(&self, pages: PageRange) -> Option<u64> {
        let end = pages.first.checked_add(pages.count)?;
        let after = self
            .areas
            .partition_point(|area| area.pages.first <= pages.first);
        let areas = &self.areas[after.checked_sub(1)?..];
        let bit = areas[0].bit + (pages.first - areas[0].pages.first);
        // The pages can cross from one area to the next.
        let mut next = pages.first;
        for area in areas {
            let area_end = area.pages.first + area.pages.count;
            if !area.added || next < area.pages.first || next >= area_end {
                return None;
            }
            if end <= area_end {
                return Some(bit);
            }
            next = area_end;
        }
        None
    }

    fn set_free(&mut self, bit: u64, count: u64) {
        for (index, mask) in masks(bit, count) {
            self.words[index] |= mask;
        }
        self.lowest = self.lowest.min(bit);
        self.free += count;
    }

    /// Makes all pages of an area free for the first time.
    fn open(&mut self, index: usize) {
        let area = &mut self.areas[index];
        area.added = true;
        let (bit, count) = (area.bit, area.pages.count);
        self.set_free(bit, count);
        self.total += count;
    }
}

impl PageAllocator for Bitmap {
    unsafe fn start(map: &MemoryMap, memory: DirectMap) -> Result<Self, StartError> {
        let mut bitmap = Self {
            words: &mut [],
            areas: &mut [],
            lowest: u64::MAX,
            free: 0,
            total: 0,
            bookkeeping: 0,
        };
        let Some(last) = areas(map).last() else {
            return Ok(bitmap);
        };
        let area_count = areas(map).count();
        let word_count = (last.bit + last.pages.count).div_ceil(64) as usize;
        let bytes = area_count * size_of::<Area>() + word_count * size_of::<u64>();
        bitmap.bookkeeping = (bytes as u64).div_ceil(PAGE_SIZE);

        // The end of the highest range that is large enough. Low memory stays free for devices
        // and for starting other CPUs.
        let host = areas(map)
            .filter(|area| area.added && area.pages.count >= bitmap.bookkeeping)
            .last()
            .ok_or(StartError)?;
        let host_left = host.pages.count - bitmap.bookkeeping;
        let table = memory.pointer(host.pages.first + host_left).cast::<Area>();

        let mut len = 0;
        for mut area in areas(map) {
            if area.pages.first == host.pages.first {
                area.pages.count = host_left;
            }
            if area.pages.count > 0 {
                // SAFETY: inside the pages taken above, which the caller leaves to the allocator.
                unsafe { table.add(len).write(area) };
                len += 1;
            }
        }
        // SAFETY: the table has room for `area_count` entries, the words follow it. Both are
        // written before they are read, and nobody else uses these pages.
        unsafe {
            let words = table.add(area_count).cast::<u64>();
            words.write_bytes(0, word_count);
            bitmap.words = slice::from_raw_parts_mut(words, word_count);
            bitmap.areas = slice::from_raw_parts_mut(table, len);
        }

        for index in 0..len {
            if bitmap.areas[index].added {
                bitmap.open(index);
            }
        }
        Ok(bitmap)
    }

    fn alloc(&mut self, count: u64, align: u64) -> Result<PageRange, AllocError> {
        if count == 0 || !align.is_power_of_two() {
            return Err(AllocError::BadRequest);
        }
        if count > self.free {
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
        for (index, mask) in masks(bit, count) {
            self.words[index] &= !mask;
        }
        if bit == self.lowest {
            self.lowest += count;
        }
        self.free -= count;
        Ok(PageRange { first, count })
    }

    unsafe fn free(&mut self, pages: PageRange) -> Result<(), FreeError> {
        if pages.count == 0 {
            return Err(FreeError);
        }
        let bit = self.bit_of(pages).ok_or(FreeError)?;
        if masks(bit, pages.count).any(|(index, mask)| self.words[index] & mask != 0) {
            return Err(FreeError);
        }
        self.set_free(bit, pages.count);
        Ok(())
    }

    unsafe fn add(&mut self, pages: PageRange) -> Result<(), AddError> {
        let pages = pages.without_page_zero().ok_or(AddError)?;
        let index = self
            .areas
            .iter()
            .position(|area| !area.added && area.pages == pages)
            .ok_or(AddError)?;
        self.open(index);
        Ok(())
    }

    fn free_pages(&self) -> u64 {
        self.free
    }

    fn total_pages(&self) -> u64 {
        self.total
    }

    fn bookkeeping_pages(&self) -> u64 {
        self.bookkeeping
    }
}
