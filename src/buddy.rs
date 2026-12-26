// SPDX-License-Identifier: GPL-2.0-or-later
//! The buddy system: blocks of 1, 2, 4 and so on up to 512 pages, each at a multiple of its size.
//!
//! A request gets the smallest free block that covers its count and its alignment, of several the
//! one that became free last. A larger one is cut in half until it fits, and the lower half is
//! used. The two halves of a block are buddies. A block that is freed is joined with its buddy if
//! that is free as a whole, then the larger block with its own buddy, and so on.
//!
//! The largest block has 2 MiB, the size of a large page. Each larger size would add a list and one
//! more step to splitting and joining, and would only help requests for more than 512 pages. They
//! are not supported.
//!
//! Two bits per page, 64 KiB per GiB, twice as much as the bitmap. The first says whether the page
//! is free. Free blocks are always joined as far as possible, so these bits also show where each
//! free block starts and ends, and whether a buddy is free as a whole. The second says whether the
//! page belongs to the same handed out block as the page before it. Without it, a free of half a
//! block or of two blocks at once would not be noticed.
//!
//! The free blocks of each size are in a list that is linked in both directions, because a buddy is
//! taken out of the middle. The links are in the first 16 bytes of each free block. Nothing else is
//! written to the pages. A link is compared with the bits, and with the link that leads back,
//! before it is used. So a list only ever starts with a free block of its size, whatever somebody
//! writes to the free pages, and nothing is handed out twice.
//!
//! Not noticed: writes behind the first 16 bytes, and a link to the next block that was changed to
//! the number of the block itself. That one hides the rest of the list.

use crate::bookkeeping::{Area, Bookkeeping, masks};
use crate::memory_map::MemoryMap;
use crate::{AddError, AllocError, DirectMap, FreeError, PageAllocator, PageRange, StartError};

/// A block of order k has 2^k pages. This is the largest order.
const LARGEST: usize = 9;

const OVERWRITTEN: &str = "a free page was overwritten";

#[derive(Clone, Copy)]
struct Block {
    /// The first page and its bit.
    page: u64,
    bit: u64,
    order: usize,
}

impl Block {
    fn size(self) -> u64 {
        1 << self.order
    }
}

/// The first pages of the neighbours in the list. The first and the last block name themselves
/// where a neighbour is missing, so a page filled with zeros does not look like the end of a list.
#[repr(C)]
struct Links {
    next: u64,
    previous: u64,
}

pub struct Buddy {
    book: Bookkeeping,
    memory: DirectMap,
    /// The first block in the list of each order.
    heads: [Option<Block>; LARGEST + 1],
}

impl Buddy {
    fn links(&self, block: Block) -> *mut Links {
        self.memory.pointer(block.page).cast()
    }

    /// The buddy, if it is free as a whole. Pages outside the memory and in ranges not yet added
    /// have no bit or one that is 0, and between ranges that do not touch there is a bit that
    /// stays 0. So the bits next to those of the block are enough to look at.
    fn free_buddy(&self, block: Block) -> Option<Block> {
        if block.order == LARGEST {
            return None;
        }
        let size = block.size();
        let bit = if block.page & size == 0 {
            block.bit + size
        } else {
            block.bit.checked_sub(size)?
        };
        let page = block.page ^ size;
        let buddy = Block { page, bit, ..block };
        self.is_free(buddy).then_some(buddy)
    }

    fn is_free(&self, block: Block) -> bool {
        masks(block.bit, block.size()).all(|(index, mask)| {
            let word = self.book.words.get(index).unwrap_or(&0);
            word & mask == mask
        })
    }

    /// The free block of this order that a link names. Reads only the bits, because the link can
    /// be any number.
    fn linked(&self, page: u64, order: usize) -> Option<Block> {
        let first = PageRange {
            first: page,
            count: 1,
        };
        let bit = self.book.bit_of(first)?;
        let block = Block { page, bit, order };
        // If the buddy were free too, this would be a part of a larger block.
        let whole = page.is_multiple_of(block.size())
            && self.is_free(block)
            && self.free_buddy(block).is_none();
        whole.then_some(block)
    }

    /// Puts a free block at the front of its list.
    fn link(&mut self, block: Block) {
        let next = self.heads[block.order].replace(block);
        // SAFETY: both blocks are free, so they are mapped and only the allocator uses them.
        unsafe {
            if let Some(next) = next {
                (*self.links(next)).previous = block.page;
            }
            self.links(block).write(Links {
                next: next.unwrap_or(block).page,
                previous: block.page,
            });
        }
    }

    /// Takes a free block out of its list.
    fn unlink(&mut self, block: Block) {
        let neighbour = |page| {
            let other = page != block.page;
            other.then(|| self.linked(page, block.order).expect(OVERWRITTEN))
        };
        // SAFETY: the block is free, so it is mapped and only the allocator uses it.
        let links = unsafe { self.links(block).read() };
        let (next, previous) = (neighbour(links.next), neighbour(links.previous));

        let head = self.heads[block.order].map(|head| head.page);
        assert!(
            previous.is_none() == (head == Some(block.page)),
            "{OVERWRITTEN}"
        );
        if let Some(next) = next {
            // SAFETY: a free block, as `linked` found.
            let links = unsafe { &mut *self.links(next) };
            assert!(links.previous == block.page, "{OVERWRITTEN}");
            links.previous = previous.unwrap_or(next).page;
        }
        if let Some(previous) = previous {
            // SAFETY: a free block, as `linked` found.
            let links = unsafe { &mut *self.links(previous) };
            assert!(links.next == block.page, "{OVERWRITTEN}");
            links.next = next.unwrap_or(previous).page;
        } else {
            self.heads[block.order] = next;
        }
    }

    /// Makes a block free that counts as handed out, and joins it as far as possible.
    fn release(&mut self, mut block: Block) {
        self.book.set_free(block.bit, block.size());
        while let Some(buddy) = self.free_buddy(block) {
            self.unlink(buddy);
            if buddy.page < block.page {
                block = buddy;
            }
            block.order += 1;
        }
        self.link(block);
    }

    /// Makes the pages of an area free, the last ones first. So the lowest block of each size is
    /// the first one in its list.
    fn release_area(&mut self, area: Area) {
        let mut left = area.pages.count;
        while left > 0 {
            // The largest block that ends here.
            let end = area.pages.first + left;
            let order = end.trailing_zeros().min(left.ilog2()) as usize;
            let order = order.min(LARGEST);
            left -= 1 << order;
            self.release(Block {
                page: area.pages.first + left,
                bit: area.bit + left,
                order,
            });
        }
    }

    /// The bit behind the handed out block that the page of `bit` belongs to.
    fn end_of_block(&self, bit: u64) -> u64 {
        let ends = |index| !self.book.second.get(index).unwrap_or(&0);
        let mut index = ((bit + 1) / 64) as usize;
        let mut word = ends(index) & (u64::MAX << ((bit + 1) % 64));
        while word == 0 {
            index += 1;
            word = ends(index);
        }
        index as u64 * 64 + u64::from(word.trailing_zeros())
    }
}

impl PageAllocator for Buddy {
    unsafe fn start(map: &MemoryMap, memory: DirectMap) -> Result<Self, StartError> {
        // SAFETY: the same promise.
        let book = unsafe { Bookkeeping::start(map, memory, 2) }?;
        let mut buddy = Self {
            book,
            memory,
            heads: [None; LARGEST + 1],
        };
        for index in (0..buddy.book.areas.len()).rev() {
            let area = buddy.book.areas[index];
            if area.added {
                buddy.release_area(area);
            }
        }
        Ok(buddy)
    }

    fn alloc(&mut self, count: u64, align: u64) -> Result<PageRange, AllocError> {
        if count == 0 || !align.is_power_of_two() {
            return Err(AllocError::BadRequest);
        }
        let size = count.max(align);
        if size > 1 << LARGEST {
            return Err(AllocError::NotSupported);
        }
        let order = size.next_power_of_two().trailing_zeros() as usize;
        let mut blocks = self.heads[order..].iter().flatten();
        let mut block = *blocks.next().ok_or(AllocError::NoMemory)?;
        self.unlink(block);
        while block.order > order {
            block.order -= 1;
            self.link(Block {
                page: block.page + block.size(),
                bit: block.bit + block.size(),
                ..block
            });
        }
        self.book.hand_out(block.bit, block.size());
        if order > 0 {
            for (index, mask) in masks(block.bit + 1, block.size() - 1) {
                self.book.second[index] |= mask;
            }
        }
        Ok(PageRange {
            first: block.page,
            count: block.size(),
        })
    }

    unsafe fn free(&mut self, pages: PageRange) -> Result<(), FreeError> {
        let bit = self.book.handed_out(pages)?;
        let inside = self.book.second[(bit / 64) as usize] >> (bit % 64) & 1 != 0;
        if inside || self.end_of_block(bit) != bit + pages.count {
            return Err(FreeError);
        }
        if pages.count > 1 {
            for (index, mask) in masks(bit + 1, pages.count - 1) {
                self.book.second[index] &= !mask;
            }
        }
        self.release(Block {
            page: pages.first,
            bit,
            order: pages.count.trailing_zeros() as usize,
        });
        Ok(())
    }

    unsafe fn add(&mut self, pages: PageRange) -> Result<(), AddError> {
        let area = self.book.add(pages)?;
        self.release_area(area);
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
