// SPDX-License-Identifier: GPL-2.0-or-later
//! What the methods share: the table of areas, one or two bits per page, and the counts.
//!
//! Holes get no bits. One bitmap from address 0 to the last page would be simpler, but its size
//! would depend on the highest address: 32 KiB for each GiB of hole, 512 TiB for a range that ends
//! at 2^64. The price is a table of areas and a search in it for each request.
//!
//! Ranges that can be added later get their bits at the start, so adding one needs no memory.

use core::slice;

use crate::memory_map::{MemoryMap, RegionKind};
use crate::{AddError, DirectMap, FreeError, PAGE_SIZE, PageRange, StartError};

/// An entry of the memory map that is Usable or can be added later.
#[derive(Clone, Copy)]
pub struct Area {
    pub pages: PageRange,
    /// Bit of the first page.
    pub bit: u64,
    pub added: bool,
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
pub fn masks(bit: u64, count: u64) -> impl Iterator<Item = (usize, u64)> {
    let end = bit + count;
    (bit / 64..end.div_ceil(64)).map(move |word| {
        let from = bit.max(word * 64);
        let len = end.min(word * 64 + 64) - from;
        (word as usize, u64::MAX >> (64 - len) << (from % 64))
    })
}

pub struct Bookkeeping {
    /// 1 = free. Bits that belong to no page stay 0.
    pub words: &'static mut [u64],
    /// A second bit for each page if the method asked for it, 0 at the start.
    pub second: &'static mut [u64],
    /// In address order, without the pages of the bookkeeping.
    pub areas: &'static mut [Area],
    /// Pages that are free.
    pub free: u64,
    /// Pages that are free or handed out.
    pub total: u64,
    /// Pages taken for the table and the bits.
    pub pages: u64,
}

impl Bookkeeping {
    /// All pages of the Usable ranges count as handed out afterwards, except those taken here. The
    /// method makes them free. `bits_per_page` is 1 or 2.
    ///
    /// # Safety
    /// As for `PageAllocator::start`.
    pub unsafe fn start(
        map: &MemoryMap,
        memory: DirectMap,
        bits_per_page: usize,
    ) -> Result<Self, StartError> {
        let mut book = Self {
            words: &mut [],
            second: &mut [],
            areas: &mut [],
            free: 0,
            total: 0,
            pages: 0,
        };
        let Some(last) = areas(map).last() else {
            return Ok(book);
        };
        let area_count = areas(map).count();
        let word_count = (last.bit + last.pages.count).div_ceil(64) as usize;
        let all_words = bits_per_page * word_count;
        let bytes = area_count * size_of::<Area>() + all_words * size_of::<u64>();
        book.pages = (bytes as u64).div_ceil(PAGE_SIZE);

        // The end of the highest range that is large enough. Low memory stays free for devices
        // and for starting other CPUs.
        let host = areas(map)
            .filter(|area| area.added && area.pages.count >= book.pages)
            .last()
            .ok_or(StartError)?;
        let host_left = host.pages.count - book.pages;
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
                book.total += if area.added { area.pages.count } else { 0 };
            }
        }
        // SAFETY: the table has room for `area_count` entries, the words follow it. Both are
        // written before they are read, and nobody else uses these pages.
        unsafe {
            let words = table.add(area_count).cast::<u64>();
            words.write_bytes(0, all_words);
            let words = slice::from_raw_parts_mut(words, all_words);
            (book.words, book.second) = words.split_at_mut(word_count);
            book.areas = slice::from_raw_parts_mut(table, len);
        }
        Ok(book)
    }

    /// The bit of the first page, if all the pages are in areas that were added.
    pub fn bit_of(&self, pages: PageRange) -> Option<u64> {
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

    pub fn is_free(&self, bit: u64) -> bool {
        self.words[(bit / 64) as usize] >> (bit % 64) & 1 != 0
    }

    /// Marks handed out pages as free.
    pub fn set_free(&mut self, bit: u64, count: u64) {
        for (index, mask) in masks(bit, count) {
            self.words[index] |= mask;
        }
        self.free += count;
    }

    /// Marks free pages as handed out.
    pub fn hand_out(&mut self, bit: u64, count: u64) {
        for (index, mask) in masks(bit, count) {
            self.words[index] &= !mask;
        }
        self.free -= count;
    }

    /// The bit of the first page, if all the pages are handed out.
    pub fn handed_out(&self, pages: PageRange) -> Result<u64, FreeError> {
        if pages.count == 0 {
            return Err(FreeError);
        }
        let bit = self.bit_of(pages).ok_or(FreeError)?;
        if masks(bit, pages.count).any(|(index, mask)| self.words[index] & mask != 0) {
            return Err(FreeError);
        }
        Ok(bit)
    }

    /// Adds a range that can be added and was not added yet. Its pages count as handed out
    /// afterwards.
    pub fn add(&mut self, pages: PageRange) -> Result<Area, AddError> {
        let pages = pages.without_page_zero().ok_or(AddError)?;
        let area = self
            .areas
            .iter_mut()
            .find(|area| !area.added && area.pages == pages)
            .ok_or(AddError)?;
        area.added = true;
        self.total += area.pages.count;
        Ok(*area)
    }
}
