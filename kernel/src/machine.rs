// SPDX-License-Identifier: GPL-2.0-or-later
//! COM1 at 115200 8N1, exceptions, the interval timer, and the QEMU device that ends the virtual
//! machine.

use core::arch::asm;
use core::fmt;
use core::sync::atomic::{AtomicU64, Ordering::Relaxed};

use crate::timing::{begin, end};

const COM1: u16 = 0x3f8;
const LINE_STATUS: u16 = COM1 + 5;
const HOLDING_EMPTY: u8 = 1 << 5;
const ALL_SENT: u8 = 1 << 6;

/// Port 0x61: bit 0 lets channel 2 of the interval timer count, bit 1 connects it to the speaker,
/// bit 5 is its output.
const TIMER_GATE: u16 = 0x61;
const TIMER_CHANNEL_2: u16 = 0x42;
const TIMER_COMMAND: u16 = 0x43;
const TIMER_HZ: f64 = 1_193_182.0;

/// Writing to the port cannot fail, so the result is ignored.
macro_rules! print {
    ($($text:tt)*) => {{
        let _ = core::fmt::Write::write_fmt(&mut $crate::machine::Serial, format_args!($($text)*));
    }};
}

macro_rules! println {
    () => {
        print!("\n")
    };
    ($($text:tt)*) => {
        print!("{}\n", format_args!($($text)*))
    };
}

pub struct Serial;

impl Serial {
    /// Waits for the last output of the firmware, then sets up the port.
    pub fn start() {
        wait_for(ALL_SENT);
        for (offset, value) in [
            (1, 0x00), // no interrupts
            (3, 0x80), // the next two writes set the divisor
            (0, 0x01), // 115200 baud
            (1, 0x00),
            (3, 0x03), // 8N1
            (2, 0x07), // FIFO on and empty
        ] {
            // SAFETY: these are the registers of the first serial port, and nothing else uses it.
            unsafe { out8(COM1 + offset, value) };
        }
    }
}

impl fmt::Write for Serial {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        for byte in text.bytes() {
            wait_for(HOLDING_EMPTY);
            // SAFETY: the data register of the first serial port takes any byte.
            unsafe { out8(COM1, byte) };
        }
        Ok(())
    }
}

/// Without this, a wrong pointer resets the machine and prints nothing. Invalid opcodes, double
/// faults, protection faults and page faults have a gate; the others end as one of these.
pub fn catch_exceptions() {
    static GATES: [AtomicU64; 30] = [const { AtomicU64::new(0) }; 30];
    let handlers: [(usize, extern "C" fn() -> !); 4] = [
        (6, exception::<6>),
        (8, exception::<8>),
        (13, exception::<13>),
        (14, exception::<14>),
    ];
    for (number, handler) in handlers {
        let address = handler as usize as u64;
        // An interrupt gate, present, with the code segment of the loader, 0x08.
        let low = address & 0xffff | 0x08 << 16 | 0x8e << 40 | (address >> 16 & 0xffff) << 48;
        GATES[number * 2].store(low, Relaxed);
        GATES[number * 2 + 1].store(address >> 32, Relaxed);
    }
    #[repr(C, packed)]
    struct Table(u16, &'static [AtomicU64; 30]);
    let table = Table(size_of_val(&GATES) as u16 - 1, &GATES);
    // SAFETY: the gates name functions that never return, and the table is never freed.
    unsafe { asm!("lidt [{}]", in(reg) &table, options(readonly, nostack, preserves_flags)) };
}

/// Never returns, so the registers need not be saved.
extern "C" fn exception<const NUMBER: u8>() -> ! {
    let address: u64;
    // SAFETY: reading cr2 changes nothing.
    unsafe { asm!("mov {}, cr2", out(reg) address, options(nomem, nostack, preserves_flags)) };
    panic!("CPU exception {NUMBER}, address of the last page fault: {address:#x}");
}

/// Ticks of the time stamp counter per nanosecond, counted while channel 2 of the interval timer
/// goes through 65536 of its own ticks, 55 ms. If the virtual machine has to wait for the host,
/// the count only gets larger, so the smallest of three is taken.
pub fn ticks_per_ns() -> f64 {
    let ticks = [(); 3].map(|()| {
        // SAFETY: nothing else uses channel 2 and the speaker. Reading port 0x61 changes nothing.
        unsafe {
            out8(TIMER_GATE, in8(TIMER_GATE) & !0b10 | 0b01);
            // Channel 2, low byte before high byte, mode 0: the output is 0 until the count ends.
            out8(TIMER_COMMAND, 0b1011_0000);
            // 0 stands for 65536. The count starts after the second byte.
            out8(TIMER_CHANNEL_2, 0);
            out8(TIMER_CHANNEL_2, 0);
            let start = begin();
            while in8(TIMER_GATE) & 1 << 5 == 0 {}
            end() - start
        }
    });
    let least = ticks.into_iter().min().unwrap_or(0);
    least as f64 * TIMER_HZ / (65536.0 * 1e9)
}

/// QEMU ends with the status `value * 2 + 1`. A machine without the device stops here.
pub fn exit(value: u32) -> ! {
    wait_for(ALL_SENT);
    // SAFETY: port 0xf4 belongs to isa-debug-exit in the virtual machine this kernel is made for.
    unsafe {
        asm!("out dx, eax", in("dx") 0xf4_u16, in("eax") value, options(nomem, nostack, preserves_flags));
    }
    loop {
        // SAFETY: stops the CPU with interrupts off; no memory is touched.
        unsafe { asm!("cli", "hlt", options(nomem, nostack)) };
    }
}

fn wait_for(status: u8) {
    // SAFETY: reading the line status register only clears its error bits.
    while unsafe { in8(LINE_STATUS) } & status == 0 {}
}

/// # Safety
/// The write must not make a device break memory or code that is in use.
unsafe fn out8(port: u16, value: u8) {
    // SAFETY: the caller answers for the effect of the write.
    unsafe {
        asm!("out dx, al", in("dx") port, in("al") value, options(nomem, nostack, preserves_flags));
    }
}

/// # Safety
/// The read must not make a device break memory or code that is in use.
unsafe fn in8(port: u16) -> u8 {
    let value;
    // SAFETY: the caller answers for the effect of the read.
    unsafe {
        asm!("in al, dx", in("dx") port, out("al") value, options(nomem, nostack, preserves_flags));
    }
    value
}
