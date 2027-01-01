// SPDX-License-Identifier: GPL-2.0-or-later
//! The memory map of the uefi-elf-loader boot info format, version 0.1, section 3.

use crate::{PAGE_SIZE, PageRange};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RegionKind {
    Reserved,
    Usable,
    BootloaderReclaimable,
    Kernel,
    AcpiReclaimable,
    AcpiNvs,
    EfiRuntime,
    Unusable,
}

impl RegionKind {
    /// Unknown values are Reserved.
    fn from_raw(raw: u32) -> Self {
        match raw {
            1 => Self::Usable,
            2 => Self::BootloaderReclaimable,
            3 => Self::Kernel,
            4 => Self::AcpiReclaimable,
            5 => Self::AcpiNvs,
            6 => Self::EfiRuntime,
            7 => Self::Unusable,
            _ => Self::Reserved,
        }
    }
}

/// One entry: base (u64), length (u64), kind (u32), reserved (u32, ignored), little-endian.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryRegion {
    pub base: u64,
    pub length: u64,
    pub kind: RegionKind,
}

impl MemoryRegion {
    pub const SIZE: usize = 24;

    pub fn from_bytes(bytes: &[u8; Self::SIZE]) -> Self {
        let field = |at| u64::from_le_bytes(core::array::from_fn(|i| bytes[at + i]));
        Self {
            base: field(0),
            length: field(8),
            // The lower half of the last 8 bytes. The upper half is the reserved field.
            kind: RegionKind::from_raw(field(16) as u32),
        }
    }

    pub fn pages(&self) -> PageRange {
        PageRange {
            first: self.base / PAGE_SIZE,
            count: self.length / PAGE_SIZE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapError {
    /// The stride is below 24 or not a multiple of 8, or the bytes are not a multiple of it.
    Stride,
    /// A base or a length is not a multiple of 4 KiB.
    Unaligned,
    /// An entry has length 0.
    Empty,
    /// An entry ends beyond 2^64.
    PastEnd,
    /// An entry starts before the end of the one before it.
    Order,
}

/// A memory map that keeps the rules: sorted, not overlapping, 4 KiB aligned.
///
/// A map that breaks one of them is refused as a whole. The loader promises these rules, so after
/// a broken one nothing else in the map can be trusted either, and a repaired map could give out
/// memory that is in use.
#[derive(Clone, Copy, Debug)]
pub struct MemoryMap<'a> {
    bytes: &'a [u8],
    stride: usize,
}

impl<'a> MemoryMap<'a> {
    /// `bytes` holds the entries, `stride` bytes apart.
    pub fn from_bytes(bytes: &'a [u8], stride: usize) -> Result<Self, MapError> {
        if stride < MemoryRegion::SIZE
            || !stride.is_multiple_of(8)
            || !bytes.len().is_multiple_of(stride)
        {
            return Err(MapError::Stride);
        }
        let map = Self { bytes, stride };
        let mut end = 0;
        for region in map.regions() {
            if !region.base.is_multiple_of(PAGE_SIZE) || !region.length.is_multiple_of(PAGE_SIZE) {
                return Err(MapError::Unaligned);
            }
            let pages = region.pages();
            if pages.count == 0 {
                return Err(MapError::Empty);
            }
            if pages.first < end {
                return Err(MapError::Order);
            }
            end = pages.first + pages.count;
            if end > u64::MAX / PAGE_SIZE + 1 {
                return Err(MapError::PastEnd);
            }
        }
        Ok(map)
    }

    pub fn regions(&self) -> impl Iterator<Item = MemoryRegion> + use<'a> {
        self.bytes
            .chunks_exact(self.stride)
            .filter_map(|entry| entry.first_chunk())
            .map(MemoryRegion::from_bytes)
    }
}
