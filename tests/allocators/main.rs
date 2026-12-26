// SPDX-License-Identifier: GPL-2.0-or-later

mod arena;
mod bitmap;
mod maps;
mod memory_map;
mod model;
mod rng;
mod shapes;
mod wrong;

use which_page_next::PageAllocator;
use which_page_next::bitmap::Bitmap;

use model::Promise;

fn on_every_map<A: PageAllocator>(promise: Promise) {
    for (name, entries) in maps::all() {
        for seed in 0..2 {
            println!("map: {name}, seed: {seed}");
            assert_eq!(model::check::<A>(&entries, seed, promise), Ok(()));
        }
    }
}

#[test]
fn bitmap_agrees_with_the_model() {
    on_every_map::<Bitmap>(|count, align| Some((count, align)));
}
