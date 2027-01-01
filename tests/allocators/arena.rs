// SPDX-License-Identifier: GPL-2.0-or-later
//! Host memory in the place of the physical memory of a map.

use std::alloc::{Layout, alloc, dealloc, handle_alloc_error};

use page_allocators::DirectMap;

use crate::maps::ALL_PAGES;

const PAGE: usize = 4096;

pub struct Arena {
    memory: *mut u8,
    layout: Layout,
    first: u64,
    count: u64,
}

impl Arena {
    /// `count` pages from page `first` on, each filled with `byte`. The page after the last one of
    /// the address space is page 0.
    pub fn new(first: u64, count: u64, byte: u8) -> Self {
        let layout = Layout::from_size_align(count as usize * PAGE, PAGE).unwrap();
        assert!(count > 0);
        // SAFETY: the size is not 0.
        let memory = unsafe { alloc(layout) };
        if memory.is_null() {
            handle_alloc_error(layout);
        }
        // SAFETY: `memory` has the size of `layout`.
        unsafe { memory.write_bytes(byte, layout.size()) };
        Self {
            memory,
            layout,
            first,
            count,
        }
    }

    pub fn direct_map(&self) -> DirectMap {
        let address = self.memory.expose_provenance() as u64;
        DirectMap {
            offset: address.wrapping_sub(self.first * PAGE as u64),
        }
    }

    pub fn len(&self) -> usize {
        self.count as usize
    }

    pub fn page(&self, index: usize) -> u64 {
        (self.first + index as u64) % ALL_PAGES
    }

    /// `None` if the page is outside the arena.
    pub fn index(&self, page: u64) -> Option<usize> {
        let index = page.checked_sub(self.first).or_else(|| {
            let below = self.first - page;
            ALL_PAGES.checked_sub(below)
        })?;
        (page < ALL_PAGES && index < self.count).then_some(index as usize)
    }

    pub fn fill(&self, index: usize, byte: u8) {
        assert!(index < self.len());
        // SAFETY: the page is inside the arena, and no reference to it exists.
        unsafe { self.memory.add(index * PAGE).write_bytes(byte, PAGE) };
    }

    pub fn is_filled(&self, index: usize, byte: u8) -> bool {
        assert!(index < self.len());
        // SAFETY: the page is inside the arena, was written in `new`, and nothing writes to it
        // while the reference exists.
        let page = unsafe { &*self.memory.add(index * PAGE).cast::<[u8; PAGE]>() };
        *page == [byte; PAGE]
    }
}

impl Drop for Arena {
    fn drop(&mut self) {
        // SAFETY: allocated in `new` with the same layout.
        unsafe { dealloc(self.memory, self.layout) };
    }
}
