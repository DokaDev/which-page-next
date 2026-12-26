// SPDX-License-Identifier: GPL-2.0-or-later
//! SplitMix64: the same seed gives the same numbers on every machine.

pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }

    /// 0 to `limit` - 1. Slightly uneven, which does not matter here.
    pub fn below(&mut self, limit: u64) -> u64 {
        self.next() % limit
    }
}
