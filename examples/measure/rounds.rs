// SPDX-License-Identifier: GPL-2.0-or-later
//! Gives the requests to a method and takes the times. The kernel compiles this file too, so there
//! is no `std` here.

use alloc::vec;
use alloc::vec::Vec;
use core::hint::black_box;

use which_page_next::memory_map::{MemoryMap, MemoryRegion, RegionKind};
use which_page_next::{AllocError, DirectMap, PageAllocator, PageRange};

use crate::requests::{Request, Work};
use crate::timing::{Clock, Readings, begin, end};

/// Pages in a block of 2 MiB.
pub const BLOCK: u64 = 512;

/// Everything that is timed is measured twice, one after the other. The tables show the average
/// of the two, and at the end how far they are apart.
const TWICE: [(); 2] = [(); 2];
/// Rounds of one measurement in which each request is timed.
const ROUNDS: usize = 10;
/// Rounds of one measurement in which only the time of all requests of a level together is taken.
const WHOLE_ROUNDS: usize = 2;
const STARTS: usize = 20;

pub type Measure = fn(&Map, &[Work], DirectMap, &Clock) -> Results;

pub struct Map {
    pub name: &'static str,
    pub entries: MemoryMap<'static>,
}

impl Map {
    pub fn usable(&self) -> impl Iterator<Item = PageRange> {
        let usable = |region: &MemoryRegion| region.kind == RegionKind::Usable;
        self.entries.regions().filter(usable).map(|r| r.pages())
    }

    pub fn usable_pages(&self) -> u64 {
        self.usable().map(|pages| pages.count).sum()
    }

    /// The first page above all Usable ones.
    pub fn end(&self) -> u64 {
        self.usable().map(|p| p.first + p.count).max().unwrap()
    }
}

/// Which pages are free, kept beside the allocator.
#[derive(Clone)]
pub struct Record {
    free: Vec<bool>,
}

impl Record {
    pub fn new(map: &Map) -> Self {
        Self {
            free: vec![false; map.end() as usize],
        }
    }

    /// Stops the program if one of the pages is free already or still in use.
    pub fn set(&mut self, pages: PageRange, free: bool) {
        for page in &mut self.free[pages.first as usize..][..pages.count as usize] {
            assert!(
                *page != free,
                "{pages:?}: {}",
                if free {
                    "already free"
                } else {
                    "already in use, or not Usable"
                }
            );
            *page = free;
        }
    }

    /// The share of the free pages in blocks of 2 MiB that are free as a whole, in percent.
    pub fn share_in_blocks(&self) -> f64 {
        let count = |pages: &[bool]| pages.iter().filter(|free| **free).count();
        let blocks = self.free.chunks(BLOCK as usize).map(count);
        let whole: usize = blocks.filter(|free| *free as u64 == BLOCK).sum();
        100.0 * whole as f64 / count(&self.free) as f64
    }
}

type Answer = Result<PageRange, AllocError>;

pub struct Results {
    /// Microseconds from the memory map to the first page.
    pub start: [f64; 2],
    pub bookkeeping: u64,
    /// Share of the free pages in free blocks of 2 MiB before the first request.
    pub blocks: f64,
    /// For each run.
    pub runs: Vec<Outcome>,
}

pub struct Outcome {
    pub levels: Vec<Level>,
    /// Share of the free pages in free blocks of 2 MiB after the requests that are not timed.
    pub blocks_later: f64,
}

#[derive(Default)]
pub struct Level {
    /// Requests for pages, and how many of them were refused.
    pub requests: u64,
    pub refused: u64,
    /// Pages in use at the end of the level, and how many of them nobody asked for.
    pub in_use: u64,
    pub lost: u64,
    /// Share of the free pages in free blocks of 2 MiB.
    pub blocks: f64,
    pub alloc: [Times; 2],
    pub free: [Times; 2],
    /// Average time of a request, from the single times and from the time of all together.
    pub average: f64,
    pub whole: f64,
}

/// Nanoseconds.
#[derive(Clone, Copy, Default)]
pub struct Times {
    pub median: f64,
    /// One request in 100 takes longer.
    pub slow: f64,
}

/// A request with the answer of the method filled in. A method gives the same answers in every
/// round, so a round needs no table of the pages in use, which would be in the way in the cache.
struct Call {
    /// The first page to be freed. 0 is a request for pages, because page 0 is never handed out.
    first: u32,
    count: u32,
}

#[derive(Default)]
struct Timer {
    alloc: Readings,
    free: Readings,
}

#[derive(Clone, Copy)]
struct Slot {
    pages: PageRange,
    asked: u64,
}

const EMPTY: Slot = Slot {
    pages: PageRange { first: 0, count: 0 },
    asked: 0,
};

// Not inlined, because a kernel calls them from many places. This also keeps the compiler from
// making a version for an alignment of 1.
#[inline(never)]
fn alloc<A: PageAllocator>(allocator: &mut A, count: u64, align: u64) -> Answer {
    allocator.alloc(count, align)
}

#[inline(never)]
fn free<A: PageAllocator>(allocator: &mut A, pages: PageRange) {
    // SAFETY: nothing uses the pages that are handed out here.
    unsafe { allocator.free(pages) }.unwrap();
}

pub fn start<A: PageAllocator>(map: &Map, memory: DirectMap) -> A {
    // SAFETY: the memory of a map is there for the allocators, and only one exists at a time.
    unsafe { A::start(&map.entries, memory) }.unwrap()
}

/// Gives the requests to the method for the first time and checks the answers. A refused request
/// leaves an empty slot, and its free is left out. A request that the method never serves is
/// counted, but not timed: it is no search for pages.
fn check<A: PageAllocator>(
    allocator: &mut A,
    requests: &[Request],
    slots: &mut [Slot],
    record: &mut Record,
    level: &mut Level,
) -> Vec<Call> {
    let mut calls = Vec::new();
    for request in requests {
        let slot = &mut slots[request.slot as usize];
        if request.count > 0 {
            let asked = u64::from(request.count);
            let answer = alloc(allocator, asked, 1);
            level.requests += 1;
            if answer != Err(AllocError::NotSupported) {
                calls.push(Call {
                    first: 0,
                    count: request.count,
                });
            }
            match answer {
                Ok(pages) => {
                    assert!(pages.count >= asked);
                    record.set(pages, false);
                    *slot = Slot { pages, asked };
                }
                Err(_) => {
                    level.refused += 1;
                    *slot = EMPTY;
                }
            }
        } else if slot.asked > 0 {
            free(allocator, slot.pages);
            record.set(slot.pages, true);
            calls.push(Call {
                first: slot.pages.first.try_into().unwrap(),
                count: slot.pages.count.try_into().unwrap(),
            });
            *slot = EMPTY;
        }
    }
    calls
}

fn play<A: PageAllocator>(allocator: &mut A, calls: &[Call]) {
    for call in calls {
        let (first, count) = (u64::from(call.first), u64::from(call.count));
        if first == 0 {
            let _ = black_box(alloc(allocator, count, black_box(1)));
        } else {
            free(allocator, PageRange { first, count });
        }
    }
}

fn play_timed<A: PageAllocator>(allocator: &mut A, calls: &[Call]) -> Timer {
    let mut timer = Timer::default();
    for call in calls {
        let (first, count) = (u64::from(call.first), u64::from(call.count));
        if first == 0 {
            let align = black_box(1);
            let _ = black_box(timer.alloc.time(|| alloc(allocator, count, align)));
        } else {
            timer
                .free
                .time(|| free(allocator, PageRange { first, count }));
        }
    }
    timer
}

pub fn measure<A: PageAllocator>(
    map: &Map,
    work: &[Work],
    memory: DirectMap,
    clock: &Clock,
) -> Results {
    let start_time = || {
        let ticks = begin();
        let mut allocator: A = start(map, memory);
        black_box(alloc(&mut allocator, 1, 1)).unwrap();
        clock.nanoseconds(end() - ticks) / 1000.0
    };
    let start_times = TWICE.map(|()| percentile(&mut [(); STARTS].map(|()| start_time()), 50));

    let (record, bookkeeping) = take_all::<A>(start(map, memory), map);
    Results {
        start: start_times,
        bookkeeping,
        blocks: record.share_in_blocks(),
        runs: work
            .iter()
            .map(|work| measure_run::<A>(work, || start(map, memory), record.clone(), clock))
            .collect(),
    }
}

/// Finds out which pages the allocator has by taking all of them. Returns them as free, and the
/// number of pages it keeps for itself.
fn take_all<A: PageAllocator>(mut allocator: A, map: &Map) -> (Record, u64) {
    let mut record = Record::new(map);
    let mut total = 0;
    while let Ok(pages) = alloc(&mut allocator, 1, 1) {
        record.set(pages, true);
        total += pages.count;
    }
    assert_eq!(total, allocator.total_pages());
    (record, allocator.bookkeeping_pages())
}

/// The requests before a level and the timed ones, as calls.
type Calls = [Vec<Call>; 2];

/// Plays all requests once with the checks. The times are still missing in the outcome.
fn first_round<A: PageAllocator>(
    mut allocator: A,
    work: &Work,
    mut record: Record,
) -> (Vec<Calls>, Outcome) {
    let mut slots = vec![EMPTY; work.slots];
    let mut checked = |requests: &[Request], record: &mut Record, level: &mut Level| {
        let calls = check(&mut allocator, requests, &mut slots, record, level);
        level.in_use = slots.iter().map(|slot| slot.pages.count).sum();
        level.lost = level.in_use - slots.iter().map(|slot| slot.asked).sum::<u64>();
        level.blocks = record.share_in_blocks();
        calls
    };
    let phases = work.phases.iter().map(|phase| {
        let mut level = Level::default();
        let calls = [&phase.before, &phase.timed]
            .map(|requests| checked(requests, &mut record, &mut level));
        (calls, level)
    });
    let (calls, levels) = phases.unzip();
    let mut later = Level::default();
    checked(&work.later, &mut record, &mut later);
    let blocks_later = later.blocks;
    (
        calls,
        Outcome {
            levels,
            blocks_later,
        },
    )
}

fn measure_run<A: PageAllocator>(
    work: &Work,
    start: impl Fn() -> A,
    record: Record,
    clock: &Clock,
) -> Outcome {
    let (calls, mut outcome) = first_round(start(), work, record);
    let round = || {
        let mut allocator = start();
        let timers = calls.iter().map(|[before, timed]| {
            play(&mut allocator, before);
            play_timed(&mut allocator, timed)
        });
        timers.collect::<Vec<_>>()
    };
    let whole_round = || {
        let mut allocator = start();
        let times = calls.iter().map(|[before, timed]| {
            play(&mut allocator, before);
            let ticks = begin();
            play(&mut allocator, timed);
            clock.nanoseconds(end() - ticks) / timed.len() as f64
        });
        times.collect::<Vec<_>>()
    };
    let measurements = TWICE.map(|()| {
        let rounds = [(); ROUNDS].map(|()| round());
        (rounds, [(); WHOLE_ROUNDS].map(|()| whole_round()))
    });

    for (index, level) in outcome.levels.iter_mut().enumerate() {
        let mut sum = 0.0;
        for (twice, readings) in [
            (
                &mut level.alloc,
                (|timer| &timer.alloc) as fn(&Timer) -> &Readings,
            ),
            (&mut level.free, |timer| &timer.free),
        ] {
            for (times, (rounds, _)) in twice.iter_mut().zip(&measurements) {
                let rounds = rounds.iter().map(|round| readings(&round[index]));
                let mut all = clock.times(rounds.collect());
                sum += all.iter().sum::<f64>();
                *times = Times {
                    median: percentile(&mut all, 50),
                    slow: percentile(&mut all, 99),
                };
            }
        }
        level.average = sum / 2.0 / calls[index][1].len() as f64;
        // As for the single times, the slower half of the rounds is left out.
        let wholes = measurements.iter().flat_map(|(_, wholes)| wholes);
        let mut wholes: Vec<_> = wholes.map(|round| round[index]).collect();
        wholes.sort_unstable_by(f64::total_cmp);
        level.whole = average(&wholes[..WHOLE_ROUNDS]);
    }
    outcome
}

pub fn average(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// 0 if there are no values.
fn percentile(values: &mut [f64], percent: usize) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    let index = values.len() * percent / 100;
    values.get(index).copied().unwrap_or(0.0)
}
