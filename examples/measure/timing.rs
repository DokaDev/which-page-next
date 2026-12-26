// SPDX-License-Identifier: GPL-2.0-or-later
//! Time of a single request.
//!
//! Reading the time stamp counter takes longer than most requests, and on some CPUs the counter
//! moves in steps of 10 ns. So the same requests are played in many rounds from the same start,
//! and each request gets the average of its readings. They begin at a random point within a step,
//! which makes the average finer than a step. The cost of the clock is read before each
//! request and subtracted. Read after it, it would include writes of the request that are still on
//! their way to memory.

use std::arch::x86_64::{__rdtscp, _mm_lfence, _mm_mfence, _rdtsc};
use std::time::{Duration, Instant};

pub struct Clock {
    ticks_per_ns: f64,
}

/// The readings of one round, in ticks.
#[derive(Default)]
pub struct Readings {
    requests: Vec<u32>,
    clock: Vec<u32>,
}

/// The fences keep the CPU from moving work across the readings.
#[inline(always)]
fn begin() -> u64 {
    // SAFETY: every x86_64 CPU has these instructions, and they touch no memory.
    unsafe {
        _mm_lfence();
        let ticks = _rdtsc();
        _mm_lfence();
        ticks
    }
}

#[inline(always)]
fn end() -> u64 {
    let mut cpu = 0;
    // SAFETY: as above; the number of the CPU is written to a local variable.
    unsafe {
        let ticks = __rdtscp(&mut cpu);
        _mm_lfence();
        ticks
    }
}

impl Readings {
    #[inline(always)]
    pub fn time<T>(&mut self, request: impl FnOnce() -> T) -> T {
        // Writes of earlier requests may still be on their way to memory.
        // SAFETY: as for the other fences.
        unsafe { _mm_mfence() };
        let start = begin();
        let clock = end() - start;
        let start = begin();
        let answer = request();
        let ticks = end() - start;
        self.requests.push(ticks.try_into().unwrap_or(u32::MAX));
        self.clock.push(clock.try_into().unwrap_or(u32::MAX));
        answer
    }

    fn total(&self) -> u64 {
        self.requests.iter().map(|ticks| u64::from(*ticks)).sum()
    }
}

impl Clock {
    pub fn new() -> Self {
        let (wall, ticks) = (Instant::now(), begin());
        while wall.elapsed() < Duration::from_millis(200) {}
        Self {
            ticks_per_ns: (end() - ticks) as f64 / wall.elapsed().as_nanos() as f64,
        }
    }

    /// Nanoseconds for each request. Other work on the machine only adds time, so the slower half
    /// of the rounds is left out.
    pub fn times(&self, mut rounds: Vec<&Readings>) -> Vec<f64> {
        rounds.sort_by_key(|round| round.total());
        rounds.truncate(rounds.len() / 2);
        let clocks = rounds.iter().flat_map(|round| &round.clock);
        let cost = self.average(&mut clocks.copied().collect::<Vec<_>>());
        let mut same = Vec::new();
        (0..rounds[0].requests.len())
            .map(|index| {
                same.clear();
                same.extend(rounds.iter().map(|round| round.requests[index]));
                self.average(&mut same) - cost
            })
            .collect()
    }

    /// The average in nanoseconds. A reading of more than 1 µs above the median was interrupted
    /// and is left out.
    fn average(&self, readings: &mut [u32]) -> f64 {
        readings.sort_unstable();
        let middle = readings.get(readings.len() / 2).copied().unwrap_or(0);
        let most = middle.saturating_add((1000.0 * self.ticks_per_ns) as u32);
        let kept = &readings[..readings.partition_point(|ticks| *ticks <= most)];
        let sum: u64 = kept.iter().map(|ticks| u64::from(*ticks)).sum();
        sum as f64 / kept.len() as f64 / self.ticks_per_ns
    }
}
