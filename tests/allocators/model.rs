// SPDX-License-Identifier: GPL-2.0-or-later
//! A slow model with one entry per page. It runs beside an allocator and complains when the
//! allocator does something the model does not allow.

use which_page_next::memory_map::MemoryMap;
use which_page_next::{AllocError, PageAllocator, PageRange};

use crate::arena::Arena;
use crate::maps::{ACPI, ALL_PAGES, BOOTLOADER, Entry, STRIDE, USABLE, encode};
use crate::rng::Rng;

const STEPS: u64 = 4000;

/// Content of all memory at the start, and of a page while it is handed out.
pub const UNTOUCHED: u8 = 0xEE;
const HANDED_OUT: u8 = 0x5A;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Page {
    /// Must not be handed out.
    Never,
    Free,
    Out,
    Bookkeeping,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Complaint {
    StartFailed,
    NotUsable,
    HandedOutTwice,
    Misaligned,
    TooFewPages,
    /// Refused although a run that the method promises to find is free.
    Refused,
    /// The kind of error does not fit the request.
    WrongError,
    /// Not all pages came back after everything was freed.
    Missing,
    WrongCount,
    FreeRefused,
    BadFreeAccepted,
    AddRefused,
    BadAddAccepted,
    /// The allocator wrote to a page that is handed out or that it does not own.
    PageWritten,
}

type Check = Result<(), Complaint>;

/// The detail goes to the output of the test, which is shown when it fails.
fn complain(complaint: Complaint, detail: impl std::fmt::Debug) -> Check {
    println!("{complaint:?}: {detail:x?}");
    Err(complaint)
}

/// For a request of (count, align): a free run of which (count, align) is enough for the method
/// to serve it. `None` if the method answers such a request with `NotSupported`.
pub type Promise = fn(u64, u64) -> Option<(u64, u64)>;

struct Model<A> {
    // Declared before the arena, so it is dropped first.
    allocator: A,
    arena: Arena,
    /// One entry per page of the arena.
    pages: Vec<Page>,
    entries: Vec<Entry>,
    handed_out: Vec<PageRange>,
    /// Ranges that can still be added.
    waiting: Vec<PageRange>,
    /// Bookkeeping pages whose place is not known yet. They count as free in `pages`.
    hidden: u64,
    promise: Promise,
    rng: Rng,
}

/// Runs `A` on the map beside the model.
pub fn check<A: PageAllocator>(entries: &[Entry], seed: u64, promise: Promise) -> Check {
    let mut model = Model::<A>::start(entries, seed, promise)?;
    // The first round shows where the bookkeeping is, the second that everything came back.
    model.take_all_and_free()?;
    model.take_all_and_free()?;
    model.refused_frees()?;
    model.refused_requests()?;
    for step in 0..STEPS {
        // Memory fills up for 500 steps, then it empties for 500.
        let share_of_requests = if step / 500 % 2 == 0 { 70 } else { 25 };
        model.random_step(share_of_requests)?;
    }
    model.free_all()?;
    model.take_all_and_free()?;
    while !model.waiting.is_empty() {
        model.add_one()?;
    }
    model.take_all_and_free()?;
    model.untouched()
}

impl<A: PageAllocator> Model<A> {
    fn start(entries: &[Entry], seed: u64, promise: Promise) -> Result<Self, Complaint> {
        let arena = arena_for(entries);
        let mut pages = vec![Page::Never; arena.len()];
        let mut waiting = Vec::new();
        for entry in entries {
            if entry.kind == USABLE {
                mark_free(&arena, &mut pages, entry.first, entry.count);
            } else if can_be_added(entry) {
                waiting.push(PageRange {
                    first: entry.first,
                    count: entry.count,
                });
            }
        }

        let bytes = encode(entries);
        let map = MemoryMap::from_bytes(&bytes, STRIDE).unwrap();
        // SAFETY: the arena holds all ranges that are usable or can be added, lives longer than
        // the allocator, and the model only touches pages that are handed out.
        let Ok(allocator) = (unsafe { A::start(&map, arena.direct_map()) }) else {
            return Err(Complaint::StartFailed);
        };
        let hidden = allocator.bookkeeping_pages();
        let model = Self {
            allocator,
            arena,
            pages,
            entries: entries.to_vec(),
            handed_out: Vec::new(),
            waiting,
            hidden,
            promise,
            rng: Rng(seed),
        };
        model.check_counts()?;
        Ok(model)
    }

    fn state(&self, page: u64) -> Page {
        self.arena
            .index(page)
            .map_or(Page::Never, |index| self.pages[index])
    }

    fn count(&self, state: Page) -> u64 {
        self.pages.iter().filter(|page| **page == state).count() as u64
    }

    fn check_counts(&self) -> Check {
        let free = self.count(Page::Free);
        let out = self.count(Page::Out);
        let allocator = &self.allocator;
        if allocator.free_pages() + self.hidden != free
            || allocator.total_pages() + self.hidden != free + out
        {
            let counts = (allocator.free_pages(), allocator.total_pages());
            return complain(Complaint::WrongCount, (counts, free, out, self.hidden));
        }
        Ok(())
    }

    /// Is there a free run of this size and alignment?
    fn fits(&self, count: u64, align: u64) -> bool {
        (0..self.pages.len()).any(|index| {
            let first = self.arena.page(index);
            first.is_multiple_of(align)
                && (first..first.saturating_add(count)).all(|page| self.state(page) == Page::Free)
        })
    }

    fn request(&mut self, count: u64, align: u64) -> Check {
        let answer = self.allocator.alloc(count, align);
        match (answer, (self.promise)(count, align)) {
            (Ok(pages), Some(_)) => self.take(pages, count, align),
            (Err(AllocError::NotSupported), None) => self.check_counts(),
            (Err(AllocError::NoMemory), Some((run, run_align))) => {
                if self.fits(run, run_align) {
                    return complain(Complaint::Refused, (count, align));
                }
                self.check_counts()
            }
            _ => complain(Complaint::WrongError, (count, align, answer)),
        }
    }

    fn take(&mut self, pages: PageRange, count: u64, align: u64) -> Check {
        let request = (pages, count, align);
        if pages.count < count {
            return complain(Complaint::TooFewPages, request);
        }
        if !pages.first.is_multiple_of(align) {
            return complain(Complaint::Misaligned, request);
        }
        for page in pages.first..pages.first + pages.count {
            match self.state(page) {
                Page::Free => {}
                Page::Out => return complain(Complaint::HandedOutTwice, request),
                Page::Never | Page::Bookkeeping => {
                    return complain(Complaint::NotUsable, request);
                }
            }
            let index = self.arena.index(page).unwrap();
            self.pages[index] = Page::Out;
            self.arena.fill(index, HANDED_OUT);
        }
        self.handed_out.push(pages);
        self.check_counts()
    }

    fn free_one(&mut self) -> Check {
        let choice = self.rng.below(self.handed_out.len() as u64) as usize;
        let pages = self.handed_out.swap_remove(choice);
        for page in pages.first..pages.first + pages.count {
            let index = self.arena.index(page).unwrap();
            if !self.arena.is_filled(index, HANDED_OUT) {
                return complain(Complaint::PageWritten, page);
            }
            self.pages[index] = Page::Free;
        }
        // SAFETY: handed out before, and the model does not touch the pages any more.
        if unsafe { self.allocator.free(pages) }.is_err() {
            return complain(Complaint::FreeRefused, pages);
        }
        self.check_counts()?;
        self.bad_free(pages.first, pages.count)
    }

    fn free_all(&mut self) -> Check {
        while !self.handed_out.is_empty() {
            self.free_one()?;
        }
        Ok(())
    }

    fn take_all_and_free(&mut self) -> Check {
        loop {
            match self.allocator.alloc(1, 1) {
                Ok(pages) => self.take(pages, 1, 1)?,
                Err(AllocError::NoMemory) => break,
                Err(error) => return complain(Complaint::WrongError, error),
            }
        }
        // Everything that is left must be bookkeeping whose place was not known.
        if self.count(Page::Free) != self.hidden {
            return complain(Complaint::Missing, self.count(Page::Free));
        }
        self.hidden = 0;
        for page in &mut self.pages {
            if *page == Page::Free {
                *page = Page::Bookkeeping;
            }
        }
        self.free_all()
    }

    /// Frees something that is not handed out as a whole.
    fn bad_free(&mut self, first: u64, count: u64) -> Check {
        let pages = PageRange { first, count };
        // SAFETY: nobody uses the pages. The allocator has to refuse them.
        if unsafe { self.allocator.free(pages) }.is_ok() {
            return complain(Complaint::BadFreeAccepted, pages);
        }
        self.check_counts()
    }

    /// Nothing is handed out here, so every free must be refused.
    fn refused_frees(&mut self) -> Check {
        for index in 0..self.arena.len() {
            self.bad_free(self.arena.page(index), 1)?;
        }
        self.bad_free(0, 1)?;
        self.bad_free(0, u64::MAX)?;
        self.bad_free(1, u64::MAX)?;
        self.bad_free(ALL_PAGES - 1, 2)?;
        self.bad_free(ALL_PAGES, 1)?;
        self.bad_free(u64::MAX, 1)
    }

    fn refused_requests(&mut self) -> Check {
        for (count, align) in [(0, 1), (1, 0), (1, 3), (0, 0)] {
            let answer = self.allocator.alloc(count, align);
            if answer != Err(AllocError::BadRequest) {
                return complain(Complaint::WrongError, (count, align, answer));
            }
        }
        for (count, align) in [(u64::MAX, 1), (1, 1 << 63), (u64::MAX, 1 << 63)] {
            match self.allocator.alloc(count, align) {
                Err(AllocError::NoMemory | AllocError::NotSupported) => {}
                Ok(pages) => self.take(pages, count, align)?,
                answer => return complain(Complaint::WrongError, (count, align, answer)),
            }
        }
        self.check_counts()
    }

    fn random_step(&mut self, share_of_requests: u64) -> Check {
        match self.rng.below(100) {
            0..3 => self.random_bad_free(),
            3 => self.bad_add(),
            4 if self.rng.below(4) == 0 && !self.waiting.is_empty() => self.add_one(),
            choice if choice < share_of_requests || self.handed_out.is_empty() => {
                // 1 to 512, small ones more often.
                let limit = 1 << self.rng.below(10);
                let count = 1 + self.rng.below(limit);
                let align = 1 << (self.rng.below(2) * self.rng.below(10));
                self.request(count, align)?;
                if (self.promise)(count, align).is_none() {
                    // Most requests are refused by a method for single pages. Without this one,
                    // almost no pages would be handed out during the random steps.
                    self.request(1, 1)?;
                }
                Ok(())
            }
            _ => self.free_one(),
        }
    }

    fn random_bad_free(&mut self) -> Check {
        if self.handed_out.is_empty() {
            return Ok(());
        }
        let choice = self.rng.below(self.handed_out.len() as u64) as usize;
        let PageRange { first, count } = self.handed_out[choice];
        self.bad_free(first, 0)?;
        // One page too many, at the end or at the start. Allowed only if that page is not out.
        if self.state(first + count) != Page::Out {
            self.bad_free(first, count + 1)?;
        }
        if self.state(first - 1) != Page::Out {
            self.bad_free(first - 1, count + 1)?;
        }
        let index = self.rng.below(self.arena.len() as u64) as usize;
        if self.pages[index] != Page::Out {
            self.bad_free(self.arena.page(index), 1)?;
        }
        Ok(())
    }

    fn add_one(&mut self) -> Check {
        let choice = self.rng.below(self.waiting.len() as u64) as usize;
        let pages = self.waiting.swap_remove(choice);
        for page in pages.first..pages.first + pages.count {
            let index = self.arena.index(page).unwrap();
            if !self.arena.is_filled(index, UNTOUCHED) {
                return complain(Complaint::PageWritten, page);
            }
        }
        // SAFETY: only the model could use the pages, and it does not.
        if unsafe { self.allocator.add(pages) }.is_err() {
            return complain(Complaint::AddRefused, pages);
        }
        mark_free(&self.arena, &mut self.pages, pages.first, pages.count);
        self.check_counts()
    }

    /// Adds an entry that must not be added, or a part of one that can be.
    fn bad_add(&mut self) -> Check {
        if self.entries.is_empty() {
            return Ok(());
        }
        let choice = self.rng.below(self.entries.len() as u64) as usize;
        let Entry { first, count, .. } = self.entries[choice];
        let mut pages = PageRange { first, count };
        if self.waiting.contains(&pages) {
            pages.count -= 1;
        }
        // SAFETY: the allocator has to refuse the pages, so it does not touch them.
        if unsafe { self.allocator.add(pages) }.is_ok() {
            return complain(Complaint::BadAddAccepted, pages);
        }
        self.check_counts()
    }

    /// Do the pages that do not belong to the allocator still have the content from the start?
    fn untouched(&self) -> Check {
        for (index, state) in self.pages.iter().enumerate() {
            if *state == Page::Never && !self.arena.is_filled(index, UNTOUCHED) {
                return complain(Complaint::PageWritten, self.arena.page(index));
            }
        }
        Ok(())
    }
}

/// Page 0 stays out.
fn mark_free(arena: &Arena, pages: &mut [Page], first: u64, count: u64) {
    for page in first.max(1)..first + count {
        pages[arena.index(page).unwrap()] = Page::Free;
    }
}

/// An entry with nothing but page 0 has nothing to add.
pub fn can_be_added(entry: &Entry) -> bool {
    matches!(entry.kind, BOOTLOADER | ACPI) && entry.first + entry.count > 1
}

/// Memory for the ranges an allocator may touch, and one page before and after them to notice
/// writes past the ends. It starts behind the largest gap, so that ranges at both ends of the
/// address space are close together in it.
pub fn arena_for(entries: &[Entry]) -> Arena {
    let ranges: Vec<_> = entries
        .iter()
        .filter(|entry| entry.kind == USABLE || can_be_added(entry))
        .collect();
    let mut previous = ranges.last();
    let gap = ranges.iter().map(|entry| {
        let end = previous.replace(entry).map_or(0, |p| p.first + p.count);
        ((ALL_PAGES + entry.first - end) % ALL_PAGES, entry.first)
    });
    let (gap, first) = gap.max().unwrap_or((ALL_PAGES, 0));
    let before = (ALL_PAGES + first - 1) % ALL_PAGES;
    Arena::new(before, ALL_PAGES - gap + 2, UNTOUCHED)
}
