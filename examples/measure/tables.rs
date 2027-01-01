// SPDX-License-Identifier: GPL-2.0-or-later
//! The results as Markdown tables. The kernel compiles this file too and has a `println` of its own.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use alloc::{format, vec};

use page_allocators::PAGE_SIZE;

use crate::requests::{LEVELS, Run};
use crate::rounds::{Level, Map, Results, Times, average};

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

/// `runs` are those that the results are from.
pub fn print(runs: &[(&str, Run)], all: &[(&Map, &str, Results)]) {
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

    for (index, (run, _)) in runs.iter().enumerate() {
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
    for (index, (run, _)) in runs.iter().enumerate() {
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
        for (index, (run, _)) in runs.iter().enumerate() {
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
