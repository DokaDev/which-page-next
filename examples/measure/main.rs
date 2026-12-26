// SPDX-License-Identifier: GPL-2.0-or-later
//! The measurements of docs/plan.md, on the host: cargo run --release --example measure
//!
//! Prints Markdown tables. Takes 2.7 GB of memory.

mod memory;
mod requests;
mod timing;

use std::hint::black_box;
use std::time::Instant;

use memory::{Map, Record};
use requests::{LEVELS, Request, Run, Work};
use timing::{Clock, Readings};
use which_page_next::bitmap::Bitmap;
use which_page_next::buddy::Buddy;
use which_page_next::list::List;
use which_page_next::{AllocError, DirectMap, PAGE_SIZE, PageAllocator, PageRange};

/// One line for each method.
const METHODS: &[(&str, Measure)] = &[
    ("bitmap", measure::<Bitmap>),
    ("list", measure::<List>),
    ("buddy", measure::<Buddy>),
];

const RUNS: [(&str, Run); 3] = [
    ("single pages", Run::Single),
    ("mixed sizes", Run::Mixed),
    ("short lifetimes", Run::Short),
];

/// Everything that is timed is measured twice, one after the other. The tables show the average
/// of the two, and at the end how far they are apart.
const TWICE: [(); 2] = [(); 2];
/// Rounds of one measurement in which each request is timed.
const ROUNDS: usize = 10;
/// Rounds of one measurement in which only the time of all requests of a level together is taken.
const WHOLE_ROUNDS: usize = 2;
const STARTS: usize = 20;

type Measure = fn(&Map, &[Work], DirectMap, &Clock) -> Results;
type Answer = Result<PageRange, AllocError>;

struct Results {
    /// Microseconds from the memory map to the first page.
    start: [f64; 2],
    bookkeeping: u64,
    /// Share of the free pages in free blocks of 2 MiB before the first request.
    blocks: f64,
    /// For each run.
    runs: Vec<Outcome>,
}

struct Outcome {
    levels: Vec<Level>,
    /// Share of the free pages in free blocks of 2 MiB after the requests that are not timed.
    blocks_later: f64,
}

#[derive(Default)]
struct Level {
    /// Requests for pages, and how many of them were refused.
    requests: u64,
    refused: u64,
    /// Pages in use at the end of the level, and how many of them nobody asked for.
    in_use: u64,
    lost: u64,
    /// Share of the free pages in free blocks of 2 MiB.
    blocks: f64,
    alloc: [Times; 2],
    free: [Times; 2],
    /// Average time of a request, from the single times and from the time of all together.
    average: f64,
    whole: f64,
}

/// Nanoseconds.
#[derive(Clone, Copy, Default)]
struct Times {
    median: f64,
    /// One request in 100 takes longer.
    slow: f64,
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

fn start<A: PageAllocator>(map: &Map, memory: DirectMap) -> A {
    // SAFETY: `prepare` reserved the memory for all maps, and only one allocator exists at a time.
    unsafe { A::start(&map.parse(), memory) }.unwrap()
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

fn measure<A: PageAllocator>(
    map: &Map,
    work: &[Work],
    memory: DirectMap,
    clock: &Clock,
) -> Results {
    let start_time = || {
        let begin = Instant::now();
        let mut allocator: A = start(map, memory);
        black_box(alloc(&mut allocator, 1, 1)).unwrap();
        begin.elapsed().as_nanos() as f64 / 1000.0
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
            let begin = Instant::now();
            play(&mut allocator, timed);
            begin.elapsed().as_nanos() as f64 / timed.len() as f64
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

fn average(values: &[f64]) -> f64 {
    values.iter().sum::<f64>() / values.len() as f64
}

/// 0 if there are no values.
fn percentile(values: &mut [f64], percent: usize) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    let index = values.len() * percent / 100;
    values.get(index).copied().unwrap_or(0.0)
}

/// The first columns are text, the others numbers.
fn print_table(title: &str, text_columns: usize, rows: &[Vec<String>]) {
    let widths: Vec<_> = (0..rows[0].len())
        .map(|column| rows.iter().map(|row| row[column].chars().count()).max())
        .map(Option::unwrap)
        .collect();
    println!("{title}\n");
    for (index, row) in rows.iter().enumerate() {
        for (column, (cell, width)) in row.iter().zip(&widths).enumerate() {
            if column < text_columns {
                print!("| {cell:width$} ");
            } else {
                print!("| {cell:>width$} ");
            }
        }
        println!("|");
        if index == 0 {
            for (column, width) in widths.iter().enumerate() {
                let end = if column < text_columns { '-' } else { ':' };
                print!("|{}{end}", "-".repeat(width + 1));
            }
            println!("|");
        }
    }
    println!();
}

fn row(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|cell| cell.to_string()).collect()
}

/// A header that ends with the levels.
fn header(cells: &[&str]) -> Vec<String> {
    let mut header = row(cells);
    header.extend(LEVELS.map(|percent| format!("{percent} %")));
    *header.last_mut().unwrap() += " again";
    header
}

fn main() {
    let clock = Clock::new();
    let (maps, memory) = memory::prepare();
    // For each map the results of each method.
    let mut all = Vec::new();
    for map in &maps {
        let work = RUNS.map(|(_, run)| requests::make(run, map.usable_pages()));
        for (method, measure) in METHODS {
            let begin = Instant::now();
            all.push((map, *method, measure(map, &work, memory, &clock)));
            let seconds = begin.elapsed().as_secs_f64();
            eprintln!("{}, {method}: {seconds:.1} s", map.name);
        }
    }
    print(&all);
}

fn print(all: &[(&Map, &str, Results)]) {
    let mut rows = vec![row(&[
        "map",
        "method",
        "first page after",
        "measured again",
        "bookkeeping",
        "per GiB",
    ])];
    for (map, method, results) in all {
        let gib = (map.usable_pages() * PAGE_SIZE) as f64 / f64::from(1 << 30);
        let bytes = (results.bookkeeping * PAGE_SIZE) as f64;
        rows.push(row(&[
            map.name,
            method,
            &format!("{:.1} µs", results.start[0]),
            &format!("{:.1} µs", results.start[1]),
            &format!("{} pages", results.bookkeeping),
            &format!("{:.0} bytes", bytes / gib),
        ]));
    }
    print_table("Start", 2, &rows);

    for (index, (run, _)) in RUNS.iter().enumerate() {
        let mut rows = vec![header(&["request", "map", "method"])];
        for request in ["alloc", "free"] {
            for (map, method, results) in all {
                let mut cells = row(&[request, map.name, method]);
                cells.extend(results.runs[index].levels.iter().map(|level| {
                    let [one, two] = if request == "alloc" {
                        level.alloc
                    } else {
                        level.free
                    };
                    let median = average(&[one.median, two.median]);
                    let slow = average(&[one.slow, two.slow]);
                    format!("{median:.0} / {slow:.0}")
                }));
                rows.push(cells);
            }
        }
        let title = format!("Time per request in ns, {run}: median / 1 % take longer than");
        print_table(&title, 3, &rows);
    }

    let mut rows = vec![header(&["run", "map", "method", "start"])];
    rows[0].push("50 % later".into());
    for (index, (run, _)) in RUNS.iter().enumerate() {
        for (map, method, results) in all {
            let mut cells = row(&[run, map.name, method, &format!("{:.1}", results.blocks)]);
            let run = &results.runs[index];
            cells.extend(
                run.levels
                    .iter()
                    .map(|level| format!("{:.1}", level.blocks)),
            );
            cells.push(format!("{:.1}", run.blocks_later));
            rows.push(cells);
        }
    }
    print_table(
        "Free pages that lie in free blocks of 2 MiB, in %",
        3,
        &rows,
    );

    // A row with nothing but zeros is left out where `keep` says so.
    let table = |title: &str, keep: fn(&Level) -> bool, cell: fn(&Level, u64) -> String| {
        let mut rows = vec![header(&["run", "map", "method"])];
        for (index, (run, _)) in RUNS.iter().enumerate() {
            for (map, method, results) in all {
                let levels = &results.runs[index].levels;
                if levels.iter().any(keep) {
                    let mut cells = row(&[run, map.name, method]);
                    cells.extend(levels.iter().map(|level| cell(level, map.usable_pages())));
                    rows.push(cells);
                }
            }
        }
        if rows.len() > 1 {
            print_table(title, 3, &rows);
        } else {
            println!("{title}: no rows\n");
        }
    };
    table(
        "Refused requests for pages (pages in use after them), rows without any left out",
        |level| level.refused > 0,
        |level, usable| {
            let percent = 100.0 * level.in_use as f64 / usable as f64;
            format!("{} of {} ({percent:.0} %)", level.refused, level.requests)
        },
    );
    table(
        "Pages lost to rounding, of the pages in use, rows without any left out",
        |level| level.lost > 0,
        |level, _| format!("{} of {}", level.lost, level.in_use),
    );
    table(
        "Average time per request in ns: from single times / from all requests together",
        |_| true,
        |level, _| format!("{:.0} / {:.0}", level.average, level.whole),
    );
    table(
        "Two measurements apart, in ns: medians / slowest 1 %",
        |_| true,
        |level, _| {
            let largest = |value: fn(&Times) -> f64| {
                [&level.alloc, &level.free]
                    .map(|[one, two]| (value(one) - value(two)).abs())
                    .into_iter()
                    .fold(0.0, f64::max)
            };
            format!("{:.1} / {:.1}", largest(|t| t.median), largest(|t| t.slow))
        },
    );
}
