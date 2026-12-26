// SPDX-License-Identifier: GPL-2.0-or-later
//! Memory for the tables of the kernel. A fixed area in .bss, so that nothing is taken from the
//! allocators that are tested.
//!
//! The size of every block is a power of two. A block that was given back is used again for the
//! next request of the same size.

use core::alloc::{GlobalAlloc, Layout};
use core::cell::UnsafeCell;
use core::ptr::null_mut;

const SIZE: usize = 64 << 20;
/// Holds the address of the next free block, and is enough alignment for all types used here.
const SMALLEST: usize = 16;

#[repr(C, align(4096))]
struct Heap {
    area: UnsafeCell<[u8; SIZE]>,
    state: UnsafeCell<State>,
}

struct State {
    /// Bytes from the start of the area that belong to blocks.
    used: usize,
    /// The first free block of each size, by the power of two.
    free: [*mut u8; usize::BITS as usize],
}

#[global_allocator]
static HEAP: Heap = Heap {
    area: UnsafeCell::new([0; SIZE]),
    state: UnsafeCell::new(State {
        used: 0,
        free: [null_mut(); usize::BITS as usize],
    }),
};

// SAFETY: only one CPU runs, and interrupts are off.
unsafe impl Sync for Heap {}

fn block_size(layout: Layout) -> usize {
    layout.size().max(SMALLEST).next_power_of_two()
}

// SAFETY: blocks do not overlap, and one is only handed out again after it was given back. They
// start at multiples of `SMALLEST`; a request for more alignment gets null.
unsafe impl GlobalAlloc for Heap {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let size = block_size(layout);
        // SAFETY: nothing else has a reference to the state, see `Sync` above.
        let state = unsafe { &mut *self.state.get() };
        let first = &mut state.free[size.trailing_zeros() as usize];
        if layout.align() > SMALLEST {
            return null_mut();
        }
        if !first.is_null() {
            let block = *first;
            // SAFETY: `dealloc` wrote the address of the next free block to this one.
            *first = unsafe { block.cast::<*mut u8>().read() };
            return block;
        }
        if size > SIZE - state.used {
            return null_mut();
        }
        // SAFETY: the block ends inside the area.
        let block = unsafe { self.area.get().cast::<u8>().add(state.used) };
        state.used += size;
        block
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        // SAFETY: nothing else has a reference to the state, see `Sync` above.
        let state = unsafe { &mut *self.state.get() };
        let first = &mut state.free[block_size(layout).trailing_zeros() as usize];
        // SAFETY: the block has at least `SMALLEST` bytes, and nobody uses it any more.
        unsafe { block.cast::<*mut u8>().write(*first) };
        *first = block;
    }
}
