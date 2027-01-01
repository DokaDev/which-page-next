// SPDX-License-Identifier: GPL-2.0-or-later
//! What the bitmap promises beyond the trait.

use page_allocators::bitmap::Bitmap;
use page_allocators::memory_map::MemoryMap;
use page_allocators::{AllocError, PageAllocator, PageRange};

use crate::arena::Arena;
use crate::maps::{ALL_PAGES, Entry, STRIDE, USABLE, encode, entry};

/// The bitmap touches only its bookkeeping, which is at the end of the highest range that is large
/// enough. Here that is the last entry, so the arena holds only the last 64 pages of it.
fn start(entries: &[Entry]) -> (Bitmap, Arena) {
    let last = entries.last().unwrap();
    let arena = Arena::new(last.first + last.count - 64, 64, 0xEE);
    let bytes = encode(entries);
    let map = MemoryMap::from_bytes(&bytes, STRIDE).unwrap();
    // SAFETY: the bookkeeping is in the arena, and no other memory is touched.
    let bitmap = unsafe { Bitmap::start(&map, arena.direct_map()) }.unwrap();
    (bitmap, arena)
}

fn pages(first: u64, count: u64) -> PageRange {
    PageRange { first, count }
}

#[test]
fn the_lowest_fitting_pages_come_first() {
    let (mut bitmap, _arena) = start(&[entry(10, 300, USABLE), entry(1000, 100, USABLE)]);
    for first in 10..310 {
        assert_eq!(bitmap.alloc(1, 1), Ok(pages(first, 1)));
    }
    assert_eq!(bitmap.alloc(1, 1), Ok(pages(1000, 1)));

    for (first, count) in [(200, 3), (20, 2), (126, 4)] {
        for page in first..first + count {
            // SAFETY: the memory of the pages is not used.
            unsafe { bitmap.free(pages(page, 1)) }.unwrap();
        }
    }
    // 126 to 129 crosses from one word to the next.
    assert_eq!(bitmap.alloc(4, 1), Ok(pages(126, 4)));
    assert_eq!(bitmap.alloc(2, 4), Ok(pages(20, 2)));
    assert_eq!(bitmap.alloc(1, 1), Ok(pages(200, 1)));
    assert_eq!(bitmap.alloc(1, 2), Ok(pages(202, 1)));
    assert_eq!(bitmap.alloc(1, 1), Ok(pages(201, 1)));
    assert_eq!(bitmap.alloc(1, 1), Ok(pages(1001, 1)));
}

/// 5 GiB: 3 GiB from address 0 and 2 GiB from 4 GiB on. The bits of the memory
/// take 40 pages, the table of areas one more. Bits for the hole would take another 8.
#[test]
fn holes_take_no_bookkeeping() {
    const GIB: u64 = 1 << 18;
    let (mut bitmap, _arena) = start(&[entry(0, 3 * GIB, USABLE), entry(4 * GIB, 2 * GIB, USABLE)]);
    assert_eq!(bitmap.bookkeeping_pages(), 41);
    assert_eq!(bitmap.total_pages(), 5 * GIB - 1 - 41);
    // Page 0 and the bookkeeping leave three whole GiB.
    for first in [GIB, 2 * GIB, 4 * GIB] {
        assert_eq!(bitmap.alloc(GIB, GIB), Ok(pages(first, GIB)));
    }
    assert_eq!(bitmap.alloc(GIB, GIB), Err(AllocError::NoMemory));

    let (bitmap, _arena) = start(&[entry(1, 99, USABLE), entry(ALL_PAGES - 99, 99, USABLE)]);
    assert_eq!(bitmap.bookkeeping_pages(), 1);
}
