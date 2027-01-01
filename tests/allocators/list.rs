// SPDX-License-Identifier: GPL-2.0-or-later
//! What the list promises beyond the trait.

use page_allocators::list::List;
use page_allocators::memory_map::MemoryMap;
use page_allocators::{AllocError, FreeError, PageAllocator, PageRange};

use crate::arena::Arena;
use crate::maps::{ALL_PAGES, BOOTLOADER, Entry, STRIDE, USABLE, encode, entry};

const UNTOUCHED: u8 = 0xEE;

/// The arena has one page more before and after the entries, so that a link in the wrong place does
/// not damage the memory of the test itself.
fn start(entries: &[Entry]) -> (List, Arena) {
    let last = entries.last().unwrap();
    let first = entries[0].first;
    let before = (ALL_PAGES + first - 1) % ALL_PAGES;
    let arena = Arena::new(before, last.first + last.count - first + 2, UNTOUCHED);
    let bytes = encode(entries);
    let map = MemoryMap::from_bytes(&bytes, STRIDE).unwrap();
    // SAFETY: the arena holds all entries, and the tests do not write to free pages.
    let list = unsafe { List::start(&map, arena.direct_map()) }.unwrap();
    (list, arena)
}

fn page(first: u64) -> PageRange {
    PageRange { first, count: 1 }
}

fn free(list: &mut List, pages: PageRange) -> Result<(), FreeError> {
    // SAFETY: the memory of the pages is not used.
    unsafe { list.free(pages) }
}

/// The next pages the list hands out, `count` of them.
fn take(list: &mut List, count: usize) -> Vec<u64> {
    (0..count)
        .map(|_| list.alloc(1, 1).unwrap().first)
        .collect()
}

#[test]
fn the_lowest_page_comes_first_after_the_start() {
    // The bookkeeping takes the last page.
    let (mut list, _arena) = start(&[
        entry(0, 4, USABLE),
        entry(9, 2, USABLE),
        entry(20, 3, USABLE),
    ]);
    assert_eq!(take(&mut list, 7), [1, 2, 3, 9, 10, 20, 21]);
    assert_eq!(list.alloc(1, 1), Err(AllocError::NoMemory));
}

#[test]
fn the_page_freed_last_comes_first() {
    let (mut list, _arena) = start(&[entry(10, 9, USABLE)]);
    take(&mut list, 5);
    for first in [12, 10, 14] {
        free(&mut list, page(first)).unwrap();
    }
    assert_eq!(take(&mut list, 1), [14]);
    free(&mut list, page(11)).unwrap();
    // Then the pages that were never handed out.
    assert_eq!(take(&mut list, 6), [11, 10, 12, 15, 16, 17]);
    assert_eq!(list.alloc(1, 1), Err(AllocError::NoMemory));
}

#[test]
fn an_added_range_comes_before_the_pages_that_are_free() {
    let entries = [
        entry(0, 4, BOOTLOADER),
        entry(4, 3, USABLE),
        entry(7, 2, BOOTLOADER),
        entry(9, 1, USABLE),
    ];
    let (mut list, _arena) = start(&entries);
    assert_eq!(take(&mut list, 1), [4]);
    // SAFETY: nobody uses the memory of the range.
    unsafe { list.add(PageRange { first: 7, count: 2 }) }.unwrap();
    assert_eq!(take(&mut list, 4), [7, 8, 5, 6]);
    // The list is empty now.
    assert_eq!(list.alloc(1, 1), Err(AllocError::NoMemory));
    // SAFETY: nobody uses the memory of the range.
    unsafe { list.add(PageRange { first: 0, count: 4 }) }.unwrap();
    assert_eq!(take(&mut list, 3), [1, 2, 3]);
    assert_eq!(list.alloc(1, 1), Err(AllocError::NoMemory));
}

#[test]
fn two_pages_cannot_be_freed_at_once() {
    let (mut list, _arena) = start(&[entry(10, 9, USABLE)]);
    take(&mut list, 2);
    let both = PageRange {
        first: 10,
        count: 2,
    };
    assert_eq!(free(&mut list, both), Err(FreeError));
    assert_eq!(take(&mut list, 1), [12]);
}

#[test]
fn only_the_first_8_bytes_of_a_page_are_written() {
    let (mut list, arena) = start(&[entry(10, 9, USABLE)]);
    for first in take(&mut list, 8) {
        free(&mut list, page(first)).unwrap();
    }
    for first in take(&mut list, 8) {
        let rest = arena.direct_map().pointer(first).wrapping_add(8);
        // SAFETY: the page is in the arena and handed out, so nothing writes to it.
        let rest = unsafe { &*rest.cast::<[u8; 4088]>() };
        assert_eq!(*rest, [UNTOUCHED; 4088], "page {first}");
    }
}

/// Writes `next` into page 10 while it is free and in front, then asks for two pages.
fn take_after_overwriting(next: u64) {
    let (mut list, arena) = start(&[entry(10, 9, USABLE)]);
    take(&mut list, 5);
    free(&mut list, page(10)).unwrap();
    // SAFETY: the page is in the arena. Writing to a free page is the mistake to be noticed.
    unsafe { arena.direct_map().pointer(10).cast::<u64>().write(next) };
    take(&mut list, 2);
}

#[test]
#[should_panic(expected = "a free page was overwritten")]
fn a_link_to_a_page_in_use_is_noticed() {
    take_after_overwriting(12);
}

#[test]
#[should_panic(expected = "a free page was overwritten")]
fn a_link_out_of_the_memory_is_noticed() {
    take_after_overwriting(0x5a5a_5a5a_5a5a_5a5a);
}
