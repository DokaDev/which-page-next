// SPDX-License-Identifier: GPL-2.0-or-later
//! Takes all pages from a method, writes to all of them, and gives them back. A mistake stops the
//! kernel.

use alloc::vec::Vec;
use core::slice;

use page_allocators::memory_map::MemoryRegion;
use page_allocators::{AllocError, DirectMap, PAGE_SIZE, PageAllocator};

use crate::rounds::{Map, Record, start};

pub type Check = fn(&Map, DirectMap);

pub fn check<A: PageAllocator>(map: &Map, memory: DirectMap) {
    // A copy in the memory of the kernel. The map itself lies in memory next to that of the pages.
    let entries: Vec<MemoryRegion> = map.entries.regions().collect();
    // The pages that may be handed out. All the others count as in use.
    let mut record = Record::new(map);
    for pages in map.usable() {
        record.set(pages, true);
    }
    let page_zero = u64::from(map.usable().any(|pages| pages.first == 0));

    let mut allocator: A = start(map, memory);
    let (total, bookkeeping) = (allocator.total_pages(), allocator.bookkeeping_pages());
    assert_eq!(allocator.free_pages(), total, "free pages at the start");
    assert_eq!(
        total + bookkeeping + page_zero,
        map.usable_pages(),
        "free pages, bookkeeping and page 0 together, and the Usable pages of the map"
    );

    // All at once: a vector that grows leaves blocks behind that are too small for it.
    let mut taken = Vec::with_capacity(total as usize);
    let end = loop {
        match allocator.alloc(1, 1) {
            Ok(pages) => {
                assert!(pages.first != 0, "page 0 was handed out");
                record.set(pages, false);
                for page in pages.first..pages.first + pages.count {
                    // SAFETY: the page is Usable and was handed out, and is not used elsewhere.
                    unsafe { words(memory, page) }.fill(page);
                }
                taken.push(pages);
            }
            Err(error) => break error,
        }
    };
    assert_eq!(end, AllocError::NoMemory, "answer after the last page");
    let count: u64 = taken.iter().map(|pages| pages.count).sum();
    assert_eq!(count, total, "pages handed out, and pages the method has");
    assert_eq!(allocator.free_pages(), 0, "free pages after the last one");

    for page in taken.iter().flat_map(|p| p.first..p.first + p.count) {
        // SAFETY: as above.
        for word in unsafe { words(memory, page) } {
            assert!(*word == page, "page {page:#x} holds {word:#x}");
        }
    }
    for pages in taken {
        // SAFETY: nothing uses the pages any more.
        let answer = unsafe { allocator.free(pages) };
        assert!(answer.is_ok(), "free of {pages:?} was refused");
    }
    let counts = (allocator.free_pages(), allocator.total_pages());
    assert_eq!(counts, (total, total), "free and all pages at the end");
    assert!(
        map.entries.regions().eq(entries),
        "the memory map has changed"
    );
    print!(" pages={total} bookkeeping={bookkeeping}");
}

/// # Safety
/// The page is mapped, and nothing else uses it as long as the answer exists.
unsafe fn words(memory: DirectMap, page: u64) -> &'static mut [u64] {
    let words = memory.pointer(page).cast();
    // SAFETY: a page is aligned and has this many words; the rest is up to the caller.
    unsafe { slice::from_raw_parts_mut(words, PAGE_SIZE as usize / size_of::<u64>()) }
}
