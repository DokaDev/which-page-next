// SPDX-License-Identifier: GPL-2.0-or-later
//! The memory maps, and host memory in the place of the physical memory.

use std::alloc::{Layout, alloc, handle_alloc_error};

use page_allocators::memory_map::{MemoryMap, MemoryRegion};
use page_allocators::{DirectMap, PAGE_SIZE};

use crate::rounds::Map;

/// No more Usable memory than this is taken from a map, the lowest first. A method may write to
/// every free page, and all of them have to fit into the 3 GB of the container.
const MOST_PAGES: u64 = 2304 << 20 >> 12;

const FILES: [(&str, &str); 3] = [
    ("256 MiB", include_str!("maps/kvm-256.txt")),
    ("holes", include_str!("maps/holes.txt")),
    ("5 GiB, cut", include_str!("maps/kvm-5120.txt")),
];

/// `text` has the lines that the kernel prints: REGION base=0x... length=0x... kind=1 Usable
fn read(name: &'static str, text: &str) -> Map {
    let mut left = MOST_PAGES * PAGE_SIZE;
    let mut bytes = Vec::new();
    for line in text.lines().filter(|line| line.starts_with("REGION")) {
        let field = |key| {
            let (_, rest) = line.split_once(key).expect("a field is missing");
            rest.split(' ').next().unwrap()
        };
        let hex = |key| u64::from_str_radix(field(key), 16).unwrap();
        let (base, mut length) = (hex("base=0x"), hex("length=0x"));
        let kind: u64 = field("kind=").parse().unwrap();
        if kind == 1 {
            length = length.min(left);
            left -= length;
        }
        if length > 0 {
            for value in [base, length, kind] {
                bytes.extend(value.to_le_bytes());
            }
        }
    }
    // As the loader stores them. Kept until the program ends, as the memory is.
    let entries = MemoryMap::from_bytes(bytes.leak(), MemoryRegion::SIZE).unwrap();
    Map { name, entries }
}

/// Reads the maps, reserves address space for the largest one, and touches the Usable pages of all
/// of them, so that the host does not have to find memory while something is timed. The memory is
/// kept until the program ends.
pub fn prepare() -> (Vec<Map>, DirectMap) {
    let maps: Vec<_> = FILES.map(|(name, text)| read(name, text)).into();
    let end = maps.iter().map(Map::end).max().unwrap();
    // On a multiple of 2 MiB, so that the host can use pages of 2 MiB, as a direct map does. It
    // is not asked to make room for them, because it then swaps out other programs.
    let layout = Layout::from_size_align((end * PAGE_SIZE) as usize, 2 << 20).unwrap();
    // SAFETY: the size is not 0.
    let memory = unsafe { alloc(layout) };
    if memory.is_null() {
        handle_alloc_error(layout);
    }
    let direct_map = DirectMap {
        offset: memory.expose_provenance() as u64,
    };
    for pages in maps.iter().flat_map(Map::usable) {
        for page in pages.first..pages.first + pages.count {
            // SAFETY: the page lies below `end`, and nothing else uses the memory yet.
            unsafe { direct_map.pointer(page).write(0) };
        }
    }
    let usage = std::fs::read_to_string("/proc/self/smaps_rollup").unwrap_or_default();
    for line in usage
        .lines()
        .filter(|line| line.starts_with("Rss") || line.starts_with("AnonHuge"))
    {
        eprintln!("{line}");
    }
    (maps, direct_map)
}
