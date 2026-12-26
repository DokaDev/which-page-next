// SPDX-License-Identifier: GPL-2.0-or-later
//! The measurements of docs/plan.md, on the host: cargo run --release --example measure
//!
//! Prints Markdown tables. Takes 2.7 GB of memory.

extern crate alloc;

mod memory;
mod requests;
mod rounds;
mod tables;
mod timing;

use std::time::{Duration, Instant};

use requests::RUNS;
use rounds::{Measure, measure};
use timing::Clock;
use which_page_next::bitmap::Bitmap;
use which_page_next::buddy::Buddy;
use which_page_next::list::List;

/// One line for each method.
const METHODS: &[(&str, Measure)] = &[
    ("bitmap", measure::<Bitmap>),
    ("list", measure::<List>),
    ("buddy", measure::<Buddy>),
];

/// Counts the ticks of the time stamp counter in 200 ms.
fn clock() -> Clock {
    let (wall, ticks) = (Instant::now(), timing::begin());
    while wall.elapsed() < Duration::from_millis(200) {}
    let ticks = timing::end() - ticks;
    Clock {
        ticks_per_ns: ticks as f64 / wall.elapsed().as_nanos() as f64,
    }
}

fn main() {
    let clock = clock();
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
    tables::print(&RUNS, &all);
}
