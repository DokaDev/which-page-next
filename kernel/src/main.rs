// SPDX-License-Identifier: GPL-2.0-or-later
//! Runs the methods on the memory map it is handed by the loader of uefi-elf-loader, and leaves QEMU:
//! first a check of each method, then the measurements of examples/measure.
#![no_std]
#![no_main]

extern crate alloc;

#[macro_use]
mod machine;
mod boot_info;
mod check;
mod heap;

// The files of the measurement on the host: the same requests, and the time is taken the same way.
#[path = "../../examples/measure/requests.rs"]
mod requests;
#[path = "../../examples/measure/rounds.rs"]
mod rounds;
#[path = "../../examples/measure/tables.rs"]
mod tables;
#[path = "../../examples/measure/timing.rs"]
mod timing;

use alloc::vec::Vec;
use core::mem::size_of;
use core::panic::PanicInfo;
use core::slice;

use boot_info::{BootInfo, MemoryRegion};
use check::{Check, check};
use page_allocators::DirectMap;
use page_allocators::bitmap::Bitmap;
use page_allocators::buddy::Buddy;
use page_allocators::list::List;
use page_allocators::memory_map::MemoryMap;
use requests::{RUNS, Run};
use rounds::{Map, Measure, measure};
use timing::Clock;

/// One line for each method.
const METHODS: &[(&str, Check, Measure)] = &[
    ("bitmap", check::<Bitmap>, measure::<Bitmap>),
    ("list", check::<List>, measure::<List>),
    ("buddy", check::<Buddy>, measure::<Buddy>),
];

/// With more pages than this, the requests of the runs with many small ranges do not fit into the
/// memory for tables, and only the run with mixed sizes is left.
const MOST_PAGES: u64 = 256 << 20 >> 12;

const SUCCESS: u32 = 0x10;
const FAILURE: u32 = 0x11;

/// The loader enters with the stack as after a call, so an ordinary function can be the entry.
#[unsafe(no_mangle)]
extern "C" fn _start(info: *const BootInfo) -> ! {
    machine::Serial::start();
    println!("\nKERNEL_START");
    machine::catch_exceptions();

    // SAFETY: the loader passes the mapped, aligned address of BootInfo.
    let magic = unsafe { (*info).magic };
    assert!(magic == boot_info::MAGIC, "BootInfo has magic {magic:#x}");
    // SAFETY: the magic is right, so this is a BootInfo, and `major` has the same place in all.
    let major = unsafe { (*info).major };
    assert!(
        major == boot_info::MAJOR,
        "BootInfo has major version {major}"
    );
    // SAFETY: as above, for this major version.
    let total_size = unsafe { (*info).total_size };
    assert!(
        total_size as usize >= size_of::<BootInfo>(),
        "BootInfo has {total_size} bytes"
    );
    // SAFETY: all fields lie within `total_size`, and nothing writes to them.
    let info = unsafe { &*info };

    let stride = info.memmap_stride;
    assert!(
        stride >= size_of::<MemoryRegion>() as u64 && stride.is_multiple_of(8),
        "memory map has a stride of {stride} bytes"
    );
    let mut usable = 0;
    for index in 0..info.memmap_count {
        let address = info.hhdm_offset + info.memmap_addr + index * stride;
        // SAFETY: the loader promises `memmap_count` entries at this distance in the direct map.
        let region = unsafe { &*(address as *const MemoryRegion) };
        println!(
            "REGION base={:#014x} length={:#014x} kind={} {}",
            region.base,
            region.length,
            region.kind,
            boot_info::kind_name(region.kind)
        );
        if region.kind == boot_info::USABLE {
            usable += region.length;
        }
    }
    println!(
        "MEMMAP entries={} usable_kib={}",
        info.memmap_count,
        usable / 1024
    );

    let address = info.hhdm_offset + info.memmap_addr;
    let len = info.memmap_count * stride;
    // SAFETY: the entries printed above. Nothing writes to them.
    let bytes = unsafe { slice::from_raw_parts(address as *const u8, len as usize) };
    let entries = MemoryMap::from_bytes(bytes, stride as usize);
    let map = Map {
        name: "kernel",
        entries: entries.expect("the memory map breaks a rule"),
    };
    run(
        &map,
        DirectMap {
            offset: info.hhdm_offset,
        },
    );
    machine::exit(SUCCESS)
}

fn run(map: &Map, memory: DirectMap) {
    // The name comes first, so that it is there if the method stops the kernel.
    for (method, check, _) in METHODS {
        print!("CHECK method={method}");
        check(map, memory);
        println!(" ok");
    }

    let clock = Clock {
        ticks_per_ns: machine::ticks_per_ns(),
    };
    println!("CLOCK ticks_per_us={:.1}", clock.ticks_per_ns * 1000.0);
    let mut runs = Vec::new();
    for (name, run) in RUNS {
        if run == Run::Mixed || map.usable_pages() <= MOST_PAGES {
            runs.push((name, run));
        } else {
            println!("LEFT_OUT run=\"{name}\" more than {MOST_PAGES} pages");
        }
    }
    let work: Vec<_> = runs
        .iter()
        .map(|(_, run)| requests::make(*run, map.usable_pages()))
        .collect();
    let mut all = Vec::new();
    for (method, _, measure) in METHODS {
        print!("TIME method={method}");
        let begin = timing::begin();
        all.push((map, *method, measure(map, &work, memory, &clock)));
        let seconds = clock.nanoseconds(timing::end() - begin) / 1e9;
        println!(" seconds={seconds:.1}");
    }
    println!();
    tables::print(&runs, &all);
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    println!("\nPANIC {info}");
    machine::exit(FAILURE)
}
