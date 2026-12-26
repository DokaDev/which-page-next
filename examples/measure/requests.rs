// SPDX-License-Identifier: GPL-2.0-or-later
//! The requests, made from a fixed seed before anything is timed. They do not depend on the
//! answers of an allocator, so every method gets the same ones.

use alloc::vec::Vec;

/// Pages in use, in percent of the Usable pages of the map. The second 50 shows what the time at
/// 99 % left behind.
pub const LEVELS: [u64; 5] = [10, 50, 90, 99, 50];

/// Requests that are timed at each level.
const TIMED: usize = 20_000;

/// In the run with short lifetimes a free takes one of this many pages handed out last, and one
/// page in `KEPT` is never freed.
const RECENT: u64 = 256;
const KEPT: u64 = 1000;

#[derive(Clone, Copy, PartialEq)]
pub enum Run {
    Single,
    Mixed,
    Short,
}

pub const RUNS: [(&str, Run); 3] = [
    ("single pages", Run::Single),
    ("mixed sizes", Run::Mixed),
    ("short lifetimes", Run::Short),
];

#[derive(Clone, Copy)]
pub struct Request {
    /// Where the pages are remembered from the request for them until they are freed.
    pub slot: u32,
    /// 0 = free the pages of the slot.
    pub count: u32,
}

/// The requests for one level.
pub struct Phase {
    /// Goes to the level and stays there for as many requests as there are ranges in use.
    pub before: Vec<Request>,
    pub timed: Vec<Request>,
}

struct Maker {
    run: Run,
    random: u64,
    /// Slots in use that may be freed, with their pages.
    live: Vec<Request>,
    vacant: Vec<u32>,
    slots: u32,
    in_use: u64,
    next: u32,
}

/// The requests of one run on one map.
pub struct Work {
    /// One for each level.
    pub phases: Vec<Phase>,
    /// Goes on at the last level until every page in use was replaced about 8 times. Not timed.
    pub later: Vec<Request>,
    pub slots: usize,
}

pub fn make(run: Run, usable: u64) -> Work {
    let mut maker = Maker {
        run,
        random: 1,
        live: Vec::new(),
        vacant: Vec::new(),
        slots: 0,
        in_use: 0,
        next: 1,
    };
    // Below the level by up to 1 % of all pages, so that several requests or several frees can
    // follow each other.
    let band = usable / 100;
    let mut least = 0;
    let mut most = 0;
    let phases = LEVELS.map(|percent| {
        most = usable * percent / 100;
        least = most - band;
        let mut before = Vec::new();
        while maker.in_use < least || maker.in_use > most {
            before.push(maker.step(least, most));
        }
        before.extend((0..maker.live.len()).map(|_| maker.step(least, most)));
        let timed = (0..TIMED).map(|_| maker.step(least, most)).collect();
        Phase { before, timed }
    });
    Work {
        phases: phases.into(),
        later: (0..16 * maker.live.len())
            .map(|_| maker.step(least, most))
            .collect(),
        slots: maker.slots as usize,
    }
}

impl Maker {
    /// SplitMix64, 0 to `limit` - 1.
    fn below(&mut self, limit: u64) -> u64 {
        self.random = self.random.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.random;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) % limit
    }

    fn step(&mut self, least: u64, most: u64) -> Request {
        let wants_more = self.in_use < least || (self.in_use <= most && self.below(2) == 0);
        if wants_more && self.in_use + u64::from(self.next) <= most {
            self.alloc()
        } else {
            self.free()
        }
    }

    fn alloc(&mut self) -> Request {
        let slot = self.vacant.pop().unwrap_or_else(|| {
            self.slots += 1;
            self.slots - 1
        });
        let request = Request {
            slot,
            count: self.next,
        };
        self.in_use += u64::from(self.next);
        if self.run != Run::Short || self.below(KEPT) != 0 {
            self.live.push(request);
        }
        if self.run == Run::Mixed {
            // 1, 2 to 3, 4 to 7 and so on up to 256 to 511 are equally likely, and so is 512.
            let smallest = 1 << self.below(10);
            self.next = (smallest + self.below(smallest)).min(512) as u32;
        }
        request
    }

    fn free(&mut self) -> Request {
        let len = self.live.len() as u64;
        let freed = if self.run == Run::Short {
            let index = len - 1 - self.below(len.min(RECENT));
            self.live.remove(index as usize)
        } else {
            let index = self.below(len);
            self.live.swap_remove(index as usize)
        };
        self.vacant.push(freed.slot);
        self.in_use -= u64::from(freed.count);
        Request { count: 0, ..freed }
    }
}
