// SPDX-License-Identifier: GPL-2.0-or-later
//! What the loader hands over: docs/boot-info.md v0.1 of uefi-elf-loader, sections 2 and 3.
//! Addresses are physical unless a comment says otherwise.

use core::mem::{align_of, offset_of, size_of};

pub const MAGIC: u64 = 0xeea6_e7b4_1e72_6fd4;
pub const MAJOR: u16 = 0;

#[repr(C)]
pub struct BootInfo {
    pub magic: u64,
    pub major: u16,
    pub minor: u16,
    pub total_size: u32,
    pub flags: u64,
    /// Virtual address of physical address 0 in the direct map.
    pub hhdm_offset: u64,
    pub memmap_addr: u64,
    pub memmap_count: u64,
    pub memmap_stride: u64,
    pub fb_addr: u64,
    pub fb_size: u64,
    pub fb_width: u32,
    pub fb_height: u32,
    pub fb_pitch: u32,
    pub fb_bpp: u16,
    pub reserved0: u16,
    pub fb_red_mask: u32,
    pub fb_green_mask: u32,
    pub fb_blue_mask: u32,
    pub reserved1: u32,
    pub rsdp_addr: u64,
    pub kernel_phys_base: u64,
    /// Virtual address.
    pub kernel_virt_base: u64,
    pub kernel_size: u64,
    pub efi_system_table: u64,
    pub efi_memmap_addr: u64,
    pub efi_memmap_size: u64,
    pub efi_desc_size: u32,
    pub efi_desc_version: u32,
}

#[repr(C)]
pub struct MemoryRegion {
    pub base: u64,
    pub length: u64,
    /// Not an enum: a later loader may write values that are unknown here.
    pub kind: u32,
    pub reserved: u32,
}

pub const USABLE: u32 = 1;

pub fn kind_name(kind: u32) -> &'static str {
    match kind {
        USABLE => "Usable",
        2 => "BootloaderReclaimable",
        3 => "Kernel",
        4 => "AcpiReclaimable",
        5 => "AcpiNvs",
        6 => "EfiRuntime",
        7 => "Unusable",
        _ => "Reserved",
    }
}

const _: () = {
    assert!(size_of::<BootInfo>() == 168);
    assert!(align_of::<BootInfo>() == 8);
    assert!(offset_of!(BootInfo, magic) == 0);
    assert!(offset_of!(BootInfo, major) == 8);
    assert!(offset_of!(BootInfo, minor) == 10);
    assert!(offset_of!(BootInfo, total_size) == 12);
    assert!(offset_of!(BootInfo, flags) == 16);
    assert!(offset_of!(BootInfo, hhdm_offset) == 24);
    assert!(offset_of!(BootInfo, memmap_addr) == 32);
    assert!(offset_of!(BootInfo, memmap_count) == 40);
    assert!(offset_of!(BootInfo, memmap_stride) == 48);
    assert!(offset_of!(BootInfo, fb_addr) == 56);
    assert!(offset_of!(BootInfo, fb_size) == 64);
    assert!(offset_of!(BootInfo, fb_width) == 72);
    assert!(offset_of!(BootInfo, fb_height) == 76);
    assert!(offset_of!(BootInfo, fb_pitch) == 80);
    assert!(offset_of!(BootInfo, fb_bpp) == 84);
    assert!(offset_of!(BootInfo, reserved0) == 86);
    assert!(offset_of!(BootInfo, fb_red_mask) == 88);
    assert!(offset_of!(BootInfo, fb_green_mask) == 92);
    assert!(offset_of!(BootInfo, fb_blue_mask) == 96);
    assert!(offset_of!(BootInfo, reserved1) == 100);
    assert!(offset_of!(BootInfo, rsdp_addr) == 104);
    assert!(offset_of!(BootInfo, kernel_phys_base) == 112);
    assert!(offset_of!(BootInfo, kernel_virt_base) == 120);
    assert!(offset_of!(BootInfo, kernel_size) == 128);
    assert!(offset_of!(BootInfo, efi_system_table) == 136);
    assert!(offset_of!(BootInfo, efi_memmap_addr) == 144);
    assert!(offset_of!(BootInfo, efi_memmap_size) == 152);
    assert!(offset_of!(BootInfo, efi_desc_size) == 160);
    assert!(offset_of!(BootInfo, efi_desc_version) == 164);

    assert!(size_of::<MemoryRegion>() == 24);
    assert!(align_of::<MemoryRegion>() == 8);
    assert!(offset_of!(MemoryRegion, base) == 0);
    assert!(offset_of!(MemoryRegion, length) == 8);
    assert!(offset_of!(MemoryRegion, kind) == 16);
    assert!(offset_of!(MemoryRegion, reserved) == 20);
};
