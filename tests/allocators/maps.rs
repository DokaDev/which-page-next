// SPDX-License-Identifier: GPL-2.0-or-later
//! Memory maps to test with. Addresses and lengths are in pages.

use crate::rng::Rng;

pub const RESERVED: u32 = 0;
pub const USABLE: u32 = 1;
pub const BOOTLOADER: u32 = 2;
pub const KERNEL: u32 = 3;
pub const ACPI: u32 = 4;
pub const ACPI_NVS: u32 = 5;
pub const UNKNOWN: u32 = 9;

/// The number of pages in 2^64 bytes.
pub const ALL_PAGES: u64 = 1 << 52;

/// Larger than an entry, as the format allows.
pub const STRIDE: usize = 32;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Entry {
    pub first: u64,
    pub count: u64,
    pub kind: u32,
}

pub fn entry(first: u64, count: u64, kind: u32) -> Entry {
    Entry { first, count, kind }
}

/// The entries as the loader stores them. The reserved field and the space up to the next entry
/// are filled with 0xEE, because nobody may read them.
pub fn encode(entries: &[Entry]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for entry in entries {
        bytes.extend((entry.first * 4096).to_le_bytes());
        bytes.extend((entry.count * 4096).to_le_bytes());
        bytes.extend(entry.kind.to_le_bytes());
        bytes.resize(bytes.len().next_multiple_of(STRIDE), 0xEE);
    }
    bytes
}

/// Shaped like the map of a PC: low memory, the hole below 1 MiB, small ranges of the firmware
/// and the loader between usable ones, some of them touching, and memory behind a second hole.
pub fn pc() -> Vec<Entry> {
    vec![
        entry(0, 160, USABLE),
        entry(256, 1300, USABLE),
        entry(1556, 70, BOOTLOADER),
        entry(1626, 40, KERNEL),
        entry(1666, 24, BOOTLOADER),
        entry(1690, 700, USABLE),
        entry(2390, 300, USABLE),
        entry(2690, 5, ACPI),
        entry(2695, 9, ACPI_NVS),
        entry(2704, 33, USABLE),
        entry(2737, 64, RESERVED),
        entry(4096, 1024, USABLE),
    ]
}

fn small_holes() -> Vec<Entry> {
    let mut rng = Rng(1);
    let mut next = 3;
    let mut entries = Vec::new();
    for _ in 0..300 {
        let count = 1 + rng.below(12);
        entries.push(entry(next, count, USABLE));
        next += count + 1 + rng.below(4);
    }
    entries
}

fn random(seed: u64) -> Vec<Entry> {
    let mut rng = Rng(seed);
    let kinds = [
        USABLE, USABLE, USABLE, BOOTLOADER, ACPI, RESERVED, KERNEL, UNKNOWN,
    ];
    let mut next = rng.below(3) * 50;
    // Large enough for the bookkeeping of any method.
    let mut entries = vec![entry(next, 40, USABLE)];
    next += 40;
    for _ in 0..rng.below(50) {
        // Every second entry touches the one before it.
        next += rng.below(2) * (1 + rng.below(130));
        let count = match rng.below(3) {
            0 => 1 + rng.below(8),
            1 => 64 * (1 + rng.below(3)),
            _ => 1 + rng.below(300),
        };
        entries.push(entry(next, count, kinds[rng.below(8) as usize]));
        next += count;
    }
    entries
}

pub fn all() -> Vec<(String, Vec<Entry>)> {
    let mut maps = vec![
        ("empty".into(), vec![]),
        ("nothing usable".into(), vec![entry(16, 50, KERNEL)]),
        ("one page".into(), vec![entry(77, 1, USABLE)]),
        ("only page 0".into(), vec![entry(0, 1, USABLE)]),
        ("usable from page 0".into(), vec![entry(0, 900, USABLE)]),
        (
            "page 0 added later".into(),
            vec![entry(0, 65, BOOTLOADER), entry(65, 400, USABLE)],
        ),
        (
            // The first range takes 63 bits and the one behind it, so the second one starts and
            // ends with a word. The page behind it is a multiple of its size.
            "last bit at the end of a word".into(),
            vec![entry(10, 63, USABLE), entry(128, 64, BOOTLOADER)],
        ),
        ("pc".into(), pc()),
        ("small holes".into(), small_holes()),
        (
            "top of the address space".into(),
            vec![
                entry(ALL_PAGES - 1000, 100, RESERVED),
                entry(ALL_PAGES - 900, 200, BOOTLOADER),
                entry(ALL_PAGES - 700, 700, USABLE),
            ],
        ),
        (
            "both ends of the address space".into(),
            vec![
                entry(0, 500, USABLE),
                entry(1 << 40, 1 << 30, RESERVED),
                entry(ALL_PAGES - 600, 600, USABLE),
            ],
        ),
    ];
    maps.extend((0..30).map(|seed| (format!("random {seed}"), random(seed))));
    maps
}
