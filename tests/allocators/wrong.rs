// SPDX-License-Identifier: GPL-2.0-or-later
//! Allocators with one mistake each. The model has to find it.

use which_page_next::bitmap::Bitmap;
use which_page_next::memory_map::MemoryMap;
use which_page_next::{
    AddError, AllocError, DirectMap, FreeError, PageAllocator, PageRange, StartError,
};

use crate::maps::pc;
use crate::model::{Complaint, check};

const NOTHING: u8 = 0;
/// Every 100th request gets the same pages as the one before.
const SAME_PAGES_TWICE: u8 = 1;
/// Every 100th request gets pages of a range that was not added yet.
const RECLAIMABLE_TOO_EARLY: u8 = 2;
/// Every 100th request gets page 0.
const PAGE_ZERO: u8 = 3;
const IGNORES_ALIGNMENT: u8 = 4;
/// Requests for more than one page get one less.
const ONE_PAGE_LESS: u8 = 5;
/// Runs that cross a multiple of 64 pages are not found.
const MISSES_RUNS: u8 = 6;
/// `NoMemory` for a request that is not valid.
const NO_MEMORY_FOR_ZERO: u8 = 7;
/// The first pages that come back are lost, and the count hides it.
const FORGETS_PAGES: u8 = 8;
/// Handed out pages still count as free.
const FREE_COUNT_STAYS: u8 = 9;
const TOTAL_ONE_TOO_HIGH: u8 = 10;
/// Pages at the start of memory are not taken back.
const REFUSES_FREE: u8 = 11;
/// A free that has to be refused is reported as done.
const ACCEPTS_ANY_FREE: u8 = 12;
/// A free stops with an error at the first bad page and has freed the ones before it.
const FREES_HALF: u8 = 13;
const NEVER_ADDS: u8 = 14;
/// An add that has to be refused is reported as done.
const ACCEPTS_ANY_ADD: u8 = 15;
/// Writes to a page after it was handed out.
const WRITES_TO_HANDED_OUT: u8 = 16;
/// Writes to page 0.
const WRITES_OUTSIDE: u8 = 17;
/// Refuses to start.
const DOES_NOT_START: u8 = 18;

/// In the map `pc`.
const RECLAIMABLE: PageRange = PageRange {
    first: 1556,
    count: 70,
};

struct Wrong<const MISTAKE: u8> {
    inner: Bitmap,
    memory: DirectMap,
    requests: u64,
    last: PageRange,
    forgotten: PageRange,
}

impl<const MISTAKE: u8> PageAllocator for Wrong<MISTAKE> {
    unsafe fn start(map: &MemoryMap, memory: DirectMap) -> Result<Self, StartError> {
        if MISTAKE == DOES_NOT_START {
            return Err(StartError);
        }
        // SAFETY: the same promise.
        let inner = unsafe { Bitmap::start(map, memory) }?;
        Ok(Self {
            inner,
            memory,
            requests: 0,
            last: PageRange { first: 0, count: 1 },
            forgotten: PageRange { first: 0, count: 0 },
        })
    }

    fn alloc(&mut self, count: u64, align: u64) -> Result<PageRange, AllocError> {
        self.requests += 1;
        let hundredth = self.requests.is_multiple_of(100);
        match MISTAKE {
            SAME_PAGES_TWICE if hundredth => return Ok(self.last),
            RECLAIMABLE_TOO_EARLY if hundredth => {
                let first = RECLAIMABLE.first;
                return Ok(PageRange { first, count });
            }
            PAGE_ZERO if hundredth => return Ok(PageRange { first: 0, count }),
            IGNORES_ALIGNMENT if align.is_power_of_two() => return self.inner.alloc(count, 1),
            NO_MEMORY_FOR_ZERO if count == 0 => return Err(AllocError::NoMemory),
            _ => {}
        }
        let mut pages = self.inner.alloc(count, align)?;
        match MISTAKE {
            ONE_PAGE_LESS if count > 1 => pages.count -= 1,
            MISSES_RUNS if pages.first / 64 != (pages.first + count - 1) / 64 => {
                // SAFETY: nobody has seen the pages yet.
                unsafe { self.inner.free(pages) }.unwrap();
                return Err(AllocError::NoMemory);
            }
            WRITES_TO_HANDED_OUT if hundredth => {
                // SAFETY: in the arena, and no reference to the page exists.
                unsafe { self.memory.pointer(self.last.first).write(0) };
            }
            WRITES_OUTSIDE if hundredth => {
                // SAFETY: the map starts at page 0, so the page is in the arena.
                unsafe { self.memory.pointer(0).write(0) };
            }
            _ => {}
        }
        self.last = pages;
        Ok(pages)
    }

    unsafe fn free(&mut self, pages: PageRange) -> Result<(), FreeError> {
        match MISTAKE {
            FORGETS_PAGES if self.forgotten.count == 0 => {
                self.forgotten = pages;
                return Ok(());
            }
            FORGETS_PAGES if self.forgotten == pages => return Err(FreeError),
            REFUSES_FREE if pages.first < 64 => return Err(FreeError),
            FREES_HALF if pages.count > 0 => {
                let end = pages.first.checked_add(pages.count).ok_or(FreeError)?;
                for first in pages.first..end {
                    // SAFETY: the same promise as for all the pages.
                    unsafe { self.inner.free(PageRange { first, count: 1 }) }?;
                }
                return Ok(());
            }
            _ => {}
        }
        // SAFETY: the same promise.
        let result = unsafe { self.inner.free(pages) };
        if MISTAKE == ACCEPTS_ANY_FREE {
            return Ok(());
        }
        result
    }

    unsafe fn add(&mut self, pages: PageRange) -> Result<(), AddError> {
        if MISTAKE == NEVER_ADDS {
            return Err(AddError);
        }
        // SAFETY: the same promise.
        let result = unsafe { self.inner.add(pages) };
        if MISTAKE == ACCEPTS_ANY_ADD {
            return Ok(());
        }
        result
    }

    fn free_pages(&self) -> u64 {
        match MISTAKE {
            FREE_COUNT_STAYS => self.inner.total_pages(),
            _ => self.inner.free_pages() + self.forgotten.count,
        }
    }

    fn total_pages(&self) -> u64 {
        self.inner.total_pages() + u64::from(MISTAKE == TOTAL_ONE_TOO_HIGH)
    }

    fn bookkeeping_pages(&self) -> u64 {
        self.inner.bookkeeping_pages()
    }
}

fn result_of<const MISTAKE: u8>() -> Result<(), Complaint> {
    check::<Wrong<MISTAKE>>(&pc(), 1, |count, align| Some((count, align)))
}

/// Without it the tests below could pass because of the wrapper itself.
#[test]
fn no_mistake_no_complaint() {
    assert_eq!(result_of::<NOTHING>(), Ok(()));
}

#[test]
fn wrong_pages_are_noticed() {
    use Complaint::*;
    assert_eq!(result_of::<SAME_PAGES_TWICE>(), Err(HandedOutTwice));
    assert_eq!(result_of::<RECLAIMABLE_TOO_EARLY>(), Err(NotUsable));
    assert_eq!(result_of::<PAGE_ZERO>(), Err(NotUsable));
    assert_eq!(result_of::<IGNORES_ALIGNMENT>(), Err(Misaligned));
    assert_eq!(result_of::<ONE_PAGE_LESS>(), Err(TooFewPages));
}

#[test]
fn wrong_refusals_are_noticed() {
    use Complaint::*;
    assert_eq!(result_of::<MISSES_RUNS>(), Err(Refused));
    assert_eq!(result_of::<NO_MEMORY_FOR_ZERO>(), Err(WrongError));
    assert_eq!(result_of::<REFUSES_FREE>(), Err(FreeRefused));
    assert_eq!(result_of::<NEVER_ADDS>(), Err(AddRefused));
    assert_eq!(result_of::<DOES_NOT_START>(), Err(StartFailed));
}

#[test]
fn wrong_counts_and_lost_pages_are_noticed() {
    use Complaint::*;
    assert_eq!(result_of::<FORGETS_PAGES>(), Err(Missing));
    assert_eq!(result_of::<FREE_COUNT_STAYS>(), Err(WrongCount));
    assert_eq!(result_of::<TOTAL_ONE_TOO_HIGH>(), Err(WrongCount));
    assert_eq!(result_of::<FREES_HALF>(), Err(WrongCount));
}

#[test]
fn accepted_mistakes_of_the_caller_are_noticed() {
    use Complaint::*;
    assert_eq!(result_of::<ACCEPTS_ANY_FREE>(), Err(BadFreeAccepted));
    assert_eq!(result_of::<ACCEPTS_ANY_ADD>(), Err(BadAddAccepted));
}

#[test]
fn wrong_writes_are_noticed() {
    use Complaint::*;
    assert_eq!(result_of::<WRITES_TO_HANDED_OUT>(), Err(PageWritten));
    assert_eq!(result_of::<WRITES_OUTSIDE>(), Err(PageWritten));
}
