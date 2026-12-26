// SPDX-License-Identifier: GPL-2.0-or-later
//! Prints the memory map it is handed by the loader of first-light and leaves QEMU.
#![no_std]
#![no_main]

mod boot_info;
mod machine;

use boot_info::{BootInfo, MemoryRegion};
use core::fmt::Write;
use core::mem::size_of;
use core::panic::PanicInfo;

const SUCCESS: u32 = 0x10;
const FAILURE: u32 = 0x11;

/// The loader enters with the stack as after a call, so an ordinary function can be the entry.
#[unsafe(no_mangle)]
extern "C" fn _start(info: *const BootInfo) -> ! {
    let mut serial = machine::Serial::start();
    // Writing to the port cannot fail, so the results of writeln are ignored.
    let _ = writeln!(serial, "\nKERNEL_START");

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
        let _ = writeln!(
            serial,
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
    let _ = writeln!(
        serial,
        "MEMMAP entries={} usable_kib={}",
        info.memmap_count,
        usable / 1024
    );
    machine::exit(SUCCESS)
}

#[panic_handler]
fn panic(info: &PanicInfo) -> ! {
    let _ = writeln!(machine::Serial::start(), "PANIC {info}");
    machine::exit(FAILURE)
}
