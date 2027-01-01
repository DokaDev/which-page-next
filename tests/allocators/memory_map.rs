// SPDX-License-Identifier: GPL-2.0-or-later
//! Reading the memory map, with the sample bytes of uefi-elf-loader in `tests/data`.

use page_allocators::memory_map::{MapError, MemoryMap, MemoryRegion, RegionKind};

use crate::maps::{ALL_PAGES, STRIDE, USABLE, encode, entry};

const SAMPLE: &[u8] = include_bytes!("../data/memory_regions.bin");
const EXPECTED: &str = include_str!("../data/expected.json");

/// The numbers in the text behind each `key`.
fn numbers<'a>(text: &'a str, key: &'a str) -> impl Iterator<Item = u64> + 'a {
    text.split(key).skip(1).map(|rest| {
        let end = rest.find([',', '\n', '"']).unwrap();
        match rest[..end].strip_prefix("0x") {
            Some(hex) => u64::from_str_radix(hex, 16).unwrap(),
            None => rest[..end].parse().unwrap(),
        }
    })
}

#[test]
fn sample_bytes_have_the_expected_values() {
    let (_, expected) = EXPECTED.split_once("\"memory_regions\"").unwrap();
    let count = numbers(expected, "\"count\": ").next().unwrap() as usize;
    let stride = numbers(expected, "\"stride\": ").next().unwrap() as usize;
    // base, length, kind and reserved of each entry.
    let values: Vec<_> = numbers(expected, "\"value\": \"").collect();
    assert_eq!((SAMPLE.len(), values.len()), (count * stride, count * 4));

    let kinds = [RegionKind::Usable, RegionKind::Unusable];
    for (index, entry) in SAMPLE.chunks_exact(stride).enumerate() {
        let region = MemoryRegion::from_bytes(entry.first_chunk().unwrap());
        let values = &values[index * 4..];
        assert_eq!((region.base, region.length), (values[0], values[1]));
        assert_eq!(region.kind, kinds[index]);
        assert_eq!(region.kind as u64, values[2]);
    }
}

/// The addresses in the sample are byte patterns and not multiples of 4 KiB.
#[test]
fn sample_bytes_are_not_a_valid_map() {
    let result = MemoryMap::from_bytes(SAMPLE, 32);
    assert_eq!(result.unwrap_err(), MapError::Unaligned);
}

#[test]
fn kinds() {
    use RegionKind::*;
    let known = [
        Reserved,
        Usable,
        BootloaderReclaimable,
        Kernel,
        AcpiReclaimable,
        AcpiNvs,
        EfiRuntime,
        Unusable,
    ];
    let kind_of = |raw| {
        let bytes = encode(&[entry(1, 1, raw)]);
        let map = MemoryMap::from_bytes(&bytes, STRIDE).unwrap();
        map.regions().next().unwrap().kind
    };
    for (raw, kind) in (0..).zip(known) {
        assert_eq!(kind_of(raw), kind);
    }
    // 257 would be Usable if only the lowest byte were read.
    for raw in [8, 257, u32::MAX] {
        assert_eq!(kind_of(raw), Reserved);
    }
}

/// Every allocator starts from a `MemoryMap`, so nothing is handed out from a refused one.
#[test]
fn maps_that_break_a_rule_are_refused() {
    let error_of = |entries: &[(u64, u64)]| {
        let mut bytes = Vec::new();
        for (base, length) in entries {
            bytes.extend(base.to_le_bytes());
            bytes.extend(length.to_le_bytes());
            bytes.extend(u64::from(USABLE).to_le_bytes());
        }
        MemoryMap::from_bytes(&bytes, MemoryRegion::SIZE).err()
    };
    const P: u64 = 4096;
    let top = (ALL_PAGES - 1) * P;
    assert_eq!(error_of(&[(P, P), (2 * P, P), (9 * P, P)]), None);
    assert_eq!(error_of(&[(P + 1, P)]), Some(MapError::Unaligned));
    assert_eq!(error_of(&[(P, P + 8)]), Some(MapError::Unaligned));
    assert_eq!(error_of(&[(P, 0)]), Some(MapError::Empty));
    // Not sorted, overlapping by one page, the same entry twice.
    assert_eq!(error_of(&[(5 * P, P), (P, P)]), Some(MapError::Order));
    assert_eq!(error_of(&[(P, 3 * P), (3 * P, P)]), Some(MapError::Order));
    assert_eq!(error_of(&[(P, P), (P, P)]), Some(MapError::Order));
    // Ending at 2^64 is allowed, one page more is not.
    assert_eq!(error_of(&[(top, P)]), None);
    assert_eq!(error_of(&[(top, 2 * P)]), Some(MapError::PastEnd));
    assert_eq!(error_of(&[(top, P), (0, P)]), Some(MapError::Order));
}

#[test]
fn stride() {
    let bytes = encode(&[entry(1, 1, USABLE), entry(5, 2, USABLE)]);
    let error_of = |bytes, stride| MemoryMap::from_bytes(bytes, stride).err();
    assert_eq!(error_of(&bytes, STRIDE), None);
    for stride in [0, 8, 16, 28] {
        assert_eq!(error_of(&bytes, stride), Some(MapError::Stride));
    }
    assert_eq!(error_of(&bytes[..40], STRIDE), Some(MapError::Stride));
}
