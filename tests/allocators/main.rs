// SPDX-License-Identifier: GPL-2.0-or-later

mod arena;
mod bitmap;
mod buddy;
mod list;
mod maps;
mod memory_map;
mod model;
mod rng;
mod shapes;
mod wrong;

use page_allocators::PageAllocator;
use page_allocators::bitmap::Bitmap;
use page_allocators::buddy::Buddy;
use page_allocators::list::List;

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

#[test]
fn list_agrees_with_the_model() {
    on_every_map::<List>(|count, align| ((count, align) == (1, 1)).then_some((1, 1)));
}

#[test]
fn buddy_agrees_with_the_model() {
    on_every_map::<Buddy>(|count, align| {
        let size = count.max(align).next_power_of_two();
        (size <= 512).then_some((size, size))
    });
}
