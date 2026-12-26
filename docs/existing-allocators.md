# How existing kernels do it

Read on 2026-12-26, in the source. Nothing was built or measured, and no code was taken.

| Kernel | Version read | Method | Block sizes | Bookkeeping |
|---|---|---|---|---|
| Linux | v6.18 | buddy system, with a small stock of pages per CPU in front | 1 to 1024 pages (4 MiB) by default | `struct page` for every page, lists per size and kind of use |
| FreeBSD | `cf678cafceed` | buddy system per memory segment | 1 to 4096 pages (16 MiB) on amd64 | `vm_page` for every page, lists per size |
| Redox, kernel | `6b7804d7` | buddy system | 1 to 1024 pages (4 MiB) | two machine words per page, shared with the reference count |
| Redox, `rmm` library | `e543cbe6` | table with one byte per page, first fit | any number of pages | 1 byte per page, inside the memory it describes |
| SerenityOS | `091b027deb78` | one buddy system per zone of 16 MiB or 1 MiB | 1 to 4096 pages, not across zones | 1 bit per pair of blocks and size, lists in a table for all pages |
| ToaruOS | `cb4782365bf6` | bitmap, lowest free page | any number of pages | 1 bit per page |
| xv6 (RISC-V) | `fa2ddcb7ca87` | list of free pages, last freed first | 1 page | none, the link is in the free page |

## List

xv6, [`kalloc.c`](https://github.com/mit-pdos/xv6-riscv/blob/riscv/kernel/kalloc.c).

- Freeing puts the page at the head of the list, allocating takes the head. Both take the same time however much memory there is.
- The page that was freed last is handed out next. It may still be in the cache.
- A page is filled with junk when it is freed and again when it is handed out, to make use after free visible.
- `kfree` checks alignment and range. It does not notice a page that is freed twice.
- Filling the list at boot touches every free page.

## Bitmap

ToaruOS, [`mmu.c`](https://github.com/klange/toaruos/blob/master/kernel/arch/x86_64/mmu.c).

- `mmu_first_frame` looks for the first word that is not all ones, then for the first zero bit in it. It starts at `lowest_available`, which moves down when a lower page is freed.
- While the low part of memory stays in use, the search starts behind it. After a page in the low part is freed and taken again, the next search walks through that part once more.
- `mmu_first_n_frames` does not use `lowest_available`. It tries each page from address 0 and tests all `n` bits for each.

## Buddy system

Described by Knowlton in 1965 ([A fast storage allocator](https://doi.org/10.1145/365628.365655)). Variants with other block sizes: Peterson and Norman, 1977 ([Buddy systems](https://doi.org/10.1145/359605.359626)). Neither paper was read here, only the reference was checked.

Blocks have 2^k pages and start at a multiple of their size. A larger block is split into two halves, the buddies. When both are free again they are joined.

- The address of the buddy is the address of the block with one bit flipped. Linux, FreeBSD and Redox all do it this way.
- To know whether the buddy is free as a whole, the size of a free block is kept with its first page. The free lists are linked in both directions, because a buddy is taken out of the middle of a list when it is joined.
- SerenityOS keeps one bit per pair instead: 1 if exactly one of the two is free. When a block is freed, the bit alone says whether to join.
- A request is rounded up to a power of two. 5 pages take 8, 9 pages take 16.
- Linux puts a freed block at the end of the list if the next larger pair is likely to be joined soon (`buddy_merge_likely`), so that it is not split again right away.
- Linux keeps separate lists by kind of use (`migratetype`), so that pages that can be moved do not mix with pages that cannot.
- FreeBSD has a separate function for a number of pages that is not a power of two, or with limits on the address (`vm_phys_alloc_contig`).

Sources: Linux [`page_alloc.c`](https://github.com/torvalds/linux/blob/v6.18/mm/page_alloc.c), [`mmzone.h`](https://github.com/torvalds/linux/blob/v6.18/include/linux/mmzone.h), [`internal.h`](https://github.com/torvalds/linux/blob/v6.18/mm/internal.h); FreeBSD [`vm_phys.c`](https://github.com/freebsd/freebsd-src/blob/main/sys/vm/vm_phys.c), [`vmparam.h`](https://github.com/freebsd/freebsd-src/blob/main/sys/amd64/include/vmparam.h); Redox [kernel](https://gitlab.redox-os.org/redox-os/kernel/-/blob/master/src/memory/mod.rs), [`rmm`](https://gitlab.redox-os.org/redox-os/rmm/-/blob/master/src/allocator/frame/buddy.rs); SerenityOS [`PhysicalZone.cpp`](https://github.com/SerenityOS/serenity/blob/master/Kernel/Memory/PhysicalZone.cpp), [`PhysicalRegion.cpp`](https://github.com/SerenityOS/serenity/blob/master/Kernel/Memory/PhysicalRegion.cpp)

## Before the allocator exists

- Linux has a second, simpler allocator for the time before: `memblock`, two lists of address ranges, memory and reserved. Everything not reserved is given to the buddy system later ([`memblock.c`](https://github.com/torvalds/linux/blob/v6.18/mm/memblock.c)).
- The `rmm` library of Redox puts the table at the start of each memory area and marks the pages of the table as used.
- xv6 needs nothing, the free pages hold the list.
