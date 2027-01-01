// SPDX-License-Identifier: GPL-2.0-or-later
//! What the buddy system promises beyond the trait.

use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};

use page_allocators::buddy::Buddy;
use page_allocators::memory_map::MemoryMap;
use page_allocators::{AllocError, FreeError, PageAllocator, PageRange};

use crate::arena::Arena;
use crate::maps::{self, BOOTLOADER, Entry, STRIDE, USABLE, encode, entry};
use crate::model::{UNTOUCHED, arena_for, can_be_added};
use crate::rng::Rng;

fn start(entries: &[Entry]) -> (Buddy, Arena) {
    let arena = arena_for(entries);
    let bytes = encode(entries);
    let map = MemoryMap::from_bytes(&bytes, STRIDE).unwrap();
    // SAFETY: the arena holds all entries, and it is dropped after the last use of the allocator.
    let buddy = unsafe { Buddy::start(&map, arena.direct_map()) }.unwrap();
    (buddy, arena)
}

fn pages(first: u64, count: u64) -> PageRange {
    PageRange { first, count }
}

fn free(buddy: &mut Buddy, pages: PageRange) -> Result<(), FreeError> {
    // SAFETY: the memory of the pages is not used.
    unsafe { buddy.free(pages) }
}

fn add(buddy: &mut Buddy, pages: PageRange) {
    // SAFETY: nobody uses the memory of the range.
    unsafe { buddy.add(pages) }.unwrap();
}

/// All that is free, taken in blocks of `count` pages, and given back.
fn free_blocks_of(buddy: &mut Buddy, counts: &[u64]) -> Vec<PageRange> {
    let mut blocks = Vec::new();
    for count in counts {
        while let Ok(block) = buddy.alloc(*count, 1) {
            blocks.push(block);
        }
    }
    for block in &blocks {
        free(buddy, *block).unwrap();
    }
    blocks.sort_unstable_by_key(|block| block.first);
    blocks
}

/// The free blocks as they are. No block is cut, because the largest ones are taken first.
fn free_blocks(buddy: &mut Buddy) -> Vec<PageRange> {
    free_blocks_of(buddy, &[512, 256, 128, 64, 32, 16, 8, 4, 2, 1])
}

/// The blocks that the free pages must form: two buddies of one page become a block of two pages,
/// then two of these a block of four, and so on.
fn joined(buddy: &mut Buddy) -> Vec<PageRange> {
    let mut blocks = free_blocks_of(buddy, &[1]);
    for size in [1, 2, 4, 8, 16, 32, 64, 128, 256] {
        let mut larger: Vec<PageRange> = Vec::new();
        for block in blocks {
            match larger.last_mut() {
                Some(lower)
                    if (lower.count, block.count) == (size, size)
                        && lower.first.is_multiple_of(2 * size)
                        && lower.first + size == block.first =>
                {
                    lower.count = 2 * size;
                }
                _ => larger.push(block),
            }
        }
        blocks = larger;
    }
    blocks
}

fn random_request(buddy: &mut Buddy, rng: &mut Rng) -> Result<PageRange, AllocError> {
    let limit = 1 << rng.below(8);
    buddy.alloc(1 + rng.below(limit), 1)
}

#[test]
fn the_smallest_block_that_fits_is_cut() {
    // The bookkeeping takes the last page and leaves two blocks of 512 pages.
    let (mut buddy, _arena) = start(&[entry(512, 1025, USABLE)]);
    assert_eq!(buddy.alloc(1, 1), Ok(pages(512, 1)));
    assert_eq!(buddy.alloc(1, 1), Ok(pages(513, 1)));
    assert_eq!(buddy.alloc(2, 1), Ok(pages(514, 2)));
    assert_eq!(buddy.alloc(3, 1), Ok(pages(516, 4)));
    assert_eq!(buddy.alloc(1, 8), Ok(pages(520, 8)));
    assert_eq!(buddy.alloc(9, 2), Ok(pages(528, 16)));
    assert_eq!(buddy.alloc(512, 512), Ok(pages(1024, 512)));
    // 544 to 1023 are free: 32, 64, 128 and 256 pages.
    assert_eq!(buddy.alloc(257, 1), Err(AllocError::NoMemory));
    assert_eq!(buddy.alloc(129, 1), Ok(pages(768, 256)));
    assert_eq!(buddy.alloc(129, 1), Err(AllocError::NoMemory));
    assert_eq!(buddy.alloc(1, 1), Ok(pages(544, 1)));
}

#[test]
fn more_than_512_pages_are_not_supported() {
    let (mut buddy, _arena) = start(&[entry(1024, 1025, USABLE)]);
    for (count, align) in [
        (513, 1),
        (1, 1024),
        (1024, 1024),
        (1 << 63, 1),
        (1, 1 << 63),
    ] {
        assert_eq!(buddy.alloc(count, align), Err(AllocError::NotSupported));
    }
    assert_eq!(buddy.alloc(512, 1), Ok(pages(1024, 512)));
    assert_eq!(buddy.alloc(512, 1), Ok(pages(1536, 512)));
    assert_eq!(buddy.alloc(512, 1), Err(AllocError::NoMemory));
    assert_eq!(buddy.alloc(513, 1), Err(AllocError::NotSupported));
}

#[test]
fn the_lowest_block_comes_first_after_the_start() {
    // The bookkeeping takes the last page.
    let (mut buddy, _arena) = start(&[
        entry(16, 16, USABLE),
        entry(64, 48, USABLE),
        entry(128, 17, USABLE),
    ]);
    for first in [16, 96, 128, 64, 80] {
        assert_eq!(buddy.alloc(16, 1), Ok(pages(first, 16)));
    }
    assert_eq!(buddy.alloc(1, 1), Err(AllocError::NoMemory));
}

#[test]
fn the_block_freed_last_comes_first() {
    let (mut buddy, _arena) = start(&[entry(16, 17, USABLE)]);
    for first in 16..32 {
        assert_eq!(buddy.alloc(1, 1), Ok(pages(first, 1)));
    }
    // The buddies stay in use, so nothing is joined.
    for first in [18, 22, 16] {
        free(&mut buddy, pages(first, 1)).unwrap();
    }
    for first in [16, 22, 18] {
        assert_eq!(buddy.alloc(1, 1), Ok(pages(first, 1)));
    }
    assert_eq!(buddy.alloc(1, 1), Err(AllocError::NoMemory));
}

/// On every map: while many blocks are in use, after all of them were freed, and after each range
/// that is added.
#[test]
fn free_blocks_are_joined_as_far_as_possible() {
    for (name, entries) in maps::all() {
        println!("map: {name}");
        let (mut buddy, _arena) = start(&entries);
        let mut rng = Rng(1);
        let mut waiting = entries.iter().filter(|entry| can_be_added(entry));
        loop {
            let at_first = free_blocks(&mut buddy);
            assert_eq!(at_first, joined(&mut buddy));

            let mut in_use = Vec::new();
            for _ in 0..300 {
                if rng.below(3) > 0 {
                    in_use.extend(random_request(&mut buddy, &mut rng));
                } else if !in_use.is_empty() {
                    let choice = rng.below(in_use.len() as u64) as usize;
                    free(&mut buddy, in_use.swap_remove(choice)).unwrap();
                }
            }
            assert_eq!(free_blocks(&mut buddy), joined(&mut buddy));
            for block in in_use {
                free(&mut buddy, block).unwrap();
            }
            assert_eq!(free_blocks(&mut buddy), at_first);

            let Some(next) = waiting.next() else { break };
            add(&mut buddy, pages(next.first, next.count));
        }
    }
}

#[test]
fn an_added_range_joins_its_neighbours() {
    // 512 to 1023 in three parts. The bookkeeping takes page 1024.
    let (mut buddy, _arena) = start(&[
        entry(512, 200, USABLE),
        entry(712, 100, BOOTLOADER),
        entry(812, 213, USABLE),
    ]);
    assert_eq!(buddy.alloc(512, 1), Err(AllocError::NoMemory));
    add(&mut buddy, pages(712, 100));
    assert_eq!(free_blocks(&mut buddy), [pages(512, 512)]);
}

/// Tries every range of up to 600 pages while some blocks are in use.
#[test]
fn only_a_whole_block_can_be_freed() {
    let entries = [
        entry(0, 300, USABLE),
        entry(300, 40, BOOTLOADER),
        entry(340, 200, USABLE),
        entry(540, 30, BOOTLOADER),
        entry(600, 90, USABLE),
    ];
    let (mut buddy, _arena) = start(&entries);
    add(&mut buddy, pages(300, 40));
    let at_first = free_blocks(&mut buddy);
    let mut in_use = Vec::new();
    for count in [1, 1, 1, 2, 2, 4, 1, 8, 8, 16, 32, 64, 1, 1, 64, 128, 128].repeat(2) {
        in_use.extend(buddy.alloc(count, 1));
    }
    for index in [20, 9, 5, 1] {
        free(&mut buddy, in_use.swap_remove(index)).unwrap();
    }
    let still_free = free_blocks(&mut buddy);

    for first in 0..700 {
        for count in 0..600 {
            let range = pages(first, count);
            if !in_use.contains(&range) {
                assert_eq!(free(&mut buddy, range), Err(FreeError), "{range:?}");
            }
        }
    }
    assert_eq!(free_blocks(&mut buddy), still_free);
    for block in in_use {
        free(&mut buddy, block).unwrap();
    }
    assert_eq!(free_blocks(&mut buddy), at_first);
}

/// 128 MiB. Two bits per page take two pages, the table of areas a part of the third.
#[test]
fn two_bits_per_page() {
    let (buddy, _arena) = start(&[entry(1 << 15, 1 << 15, USABLE)]);
    assert_eq!(buddy.bookkeeping_pages(), 3);
    assert_eq!(buddy.total_pages(), (1 << 15) - 3);
}

#[test]
fn only_the_first_16_bytes_of_a_block_are_written() {
    // The bookkeeping takes page 1024.
    let (mut buddy, arena) = start(&[entry(512, 513, USABLE)]);
    assert_eq!(buddy.alloc(512, 1), Ok(pages(512, 512)));
    for page in 513..1024 {
        assert!(arena.is_filled(arena.index(page).unwrap(), UNTOUCHED));
    }
    free(&mut buddy, pages(512, 512)).unwrap();

    // After blocks started at many pages, the rest of each page is still untouched.
    let mut rng = Rng(1);
    for _ in 0..200 {
        let in_use: Vec<_> = (0..20)
            .filter_map(|_| random_request(&mut buddy, &mut rng).ok())
            .collect();
        for block in in_use {
            free(&mut buddy, block).unwrap();
        }
    }
    while let Ok(page) = buddy.alloc(1, 1) {
        let rest = arena.direct_map().pointer(page.first).wrapping_add(16);
        // SAFETY: the page is in the arena and handed out, so nothing writes to it.
        let rest = unsafe { &*rest.cast::<[u8; 4080]>() };
        assert_eq!(*rest, [UNTOUCHED; 4080], "{page:?}");
    }
}

/// Runs `action`. Returns whether it stopped because a free page was overwritten.
fn is_noticed(action: impl FnOnce()) -> bool {
    let Err(panic) = catch_unwind(AssertUnwindSafe(action)) else {
        return false;
    };
    let message = panic.downcast_ref::<String>().map(String::as_str);
    let message = message.or(panic.downcast_ref::<&str>().copied());
    assert_eq!(message, Some("a free page was overwritten"));
    true
}

const NEXT: usize = 0;
const PREVIOUS: usize = 1;

/// Overwrites one of the two links, or what would be one if the page were free.
fn set_link(arena: &Arena, page: u64, link: usize, number: u64) {
    assert!(arena.index(page).is_some() && link < 2);
    let links = arena.direct_map().pointer(page).cast::<u64>();
    // SAFETY: the page is in the arena. Writing to a free page is the mistake to be noticed.
    unsafe { links.add(link).write(number) };
}

fn links(arena: &Arena, page: u64) -> [u64; 2] {
    assert!(arena.index(page).is_some());
    // SAFETY: the page is in the arena, which was written as a whole when it was made.
    unsafe { arena.direct_map().pointer(page).cast::<[u64; 2]>().read() }
}

/// Pages 26, 22 and 18 are in the list of single pages, in this order. 16 to 31 are usable, all
/// others of them are in use, and 32 is the bookkeeping.
fn three_free_pages() -> (Buddy, Arena) {
    let (mut buddy, arena) = start(&[entry(16, 17, USABLE)]);
    while buddy.alloc(1, 1).is_ok() {}
    for first in [18, 22, 26] {
        free(&mut buddy, pages(first, 1)).unwrap();
    }
    (buddy, arena)
}

#[test]
fn an_overwritten_link_is_noticed() {
    let nothing_wrong = |action: fn(&mut Buddy)| {
        let (mut buddy, _arena) = three_free_pages();
        assert!(!is_noticed(|| action(&mut buddy)));
    };
    let take_the_first = |buddy: &mut Buddy| assert!(buddy.alloc(1, 1).is_ok());
    let join_the_second = |buddy: &mut Buddy| free(buddy, pages(23, 1)).unwrap();
    nothing_wrong(take_the_first);
    nothing_wrong(join_the_second);

    // Numbers that are no page of the memory, the pages next to it, one in use, the bookkeeping,
    // and a free one that is not the neighbour.
    let numbers = [
        0,
        1,
        u64::MAX,
        0x5a5a_5a5a_5a5a_5a5a,
        1 << 52,
        15,
        33,
        19,
        32,
    ];
    for link in [NEXT, PREVIOUS] {
        for number in numbers.into_iter().chain([18]) {
            let (mut buddy, arena) = three_free_pages();
            set_link(&arena, 26, link, number);
            assert!(is_noticed(|| take_the_first(&mut buddy)), "{link} {number}");
        }
        for number in numbers
            .into_iter()
            .chain([if link == NEXT { 26 } else { 18 }])
        {
            let (mut buddy, arena) = three_free_pages();
            set_link(&arena, 22, link, number);
            assert!(
                is_noticed(|| join_the_second(&mut buddy)),
                "{link} {number}"
            );
        }
    }
}

/// Links that fit together, but not to the head of the list.
#[test]
fn a_wrong_first_block_is_noticed() {
    // The second block says that it is the first one.
    let (mut buddy, arena) = three_free_pages();
    set_link(&arena, 22, PREVIOUS, 22);
    assert!(is_noticed(|| free(&mut buddy, pages(23, 1)).unwrap()));

    // The first block says that the last one comes before it, and the last one agrees.
    let (mut buddy, arena) = three_free_pages();
    set_link(&arena, 26, PREVIOUS, 18);
    set_link(&arena, 18, NEXT, 26);
    assert!(is_noticed(|| assert!(buddy.alloc(1, 1).is_ok())));
}

/// The link and the one that leads back fit together, but the block has another size.
#[test]
fn a_link_to_a_block_of_another_size_is_noticed() {
    let blocks = || {
        let (mut buddy, arena) = start(&[entry(16, 17, USABLE)]);
        while buddy.alloc(1, 1).is_ok() {}
        for first in [20, 21, 24, 28, 29, 30, 31] {
            free(&mut buddy, pages(first, 1)).unwrap();
        }
        assert_eq!(
            free_blocks(&mut buddy),
            [pages(20, 2), pages(24, 1), pages(28, 4)]
        );
        (buddy, arena)
    };
    let take_two = |buddy: &mut Buddy| assert_eq!(buddy.alloc(2, 1), Ok(pages(20, 2)));
    let (mut buddy, _arena) = blocks();
    take_two(&mut buddy);
    // A single page, a block of 4 pages, and the second half of it.
    for other in [24, 28, 30] {
        let (mut buddy, arena) = blocks();
        set_link(&arena, 20, NEXT, other);
        set_link(&arena, other, PREVIOUS, 20);
        assert!(is_noticed(|| take_two(&mut buddy)), "{other}");
    }
}

/// Writes links that fit together into random pages, free ones and pages in use. The allocator may
/// stop, but until then it must hand out free pages only and leave the others alone.
#[test]
fn no_page_is_handed_out_twice_whatever_is_in_the_pages() {
    // The bookkeeping takes page 69.
    let entries = [
        entry(3, 30, USABLE),
        entry(33, 9, USABLE),
        entry(50, 20, USABLE),
    ];
    let usable: Vec<u64> = (3..42).chain(50..69).collect();
    let mut stopped = 0;
    for seed in 0..3000 {
        let (mut buddy, arena) = start(&entries);
        let mut rng = Rng(seed);
        let mut blocks: Vec<PageRange> = Vec::new();
        // For each page in use the first 16 bytes.
        let mut in_use: BTreeMap<u64, [u64; 2]> = BTreeMap::new();
        stopped += u32::from(is_noticed(|| {
            for _ in 0..100 {
                match rng.below(40) {
                    0 => {
                        let mut any = || usable[rng.below(usable.len() as u64) as usize];
                        let (one, other) = (any(), any());
                        set_link(&arena, one, NEXT, other);
                        set_link(&arena, other, PREVIOUS, one);
                        for (page, content) in &mut in_use {
                            if [one, other].contains(page) {
                                *content = links(&arena, *page);
                            }
                        }
                    }
                    1..21 => {
                        let limit = 1 << rng.below(5);
                        let Ok(block) = buddy.alloc(1 + rng.below(limit), 1) else {
                            continue;
                        };
                        for page in block.first..block.first + block.count {
                            assert!(usable.contains(&page), "page {page} is not usable");
                            let before = in_use.insert(page, links(&arena, page));
                            assert_eq!(before, None, "page {page} was in use");
                        }
                        blocks.push(block);
                    }
                    _ if !blocks.is_empty() => {
                        let block = blocks.swap_remove(rng.below(blocks.len() as u64) as usize);
                        for page in block.first..block.first + block.count {
                            assert_eq!(in_use.remove(&page), Some(links(&arena, page)));
                        }
                        free(&mut buddy, block).unwrap();
                    }
                    _ => {}
                }
            }
        }));
        for (page, content) in in_use {
            assert_eq!(content, links(&arena, page), "page {page}, seed {seed}");
        }
    }
    // Both have to happen often, or the test shows little.
    println!("stopped in {stopped} of 3000 runs");
    assert!((300..2700).contains(&stopped));
}
