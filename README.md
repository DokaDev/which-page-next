# which-page-next

Research notes: how a kernel hands out physical memory in 4 KiB pages and takes it back, x86_64.
Three methods built and compared: a bitmap, a list of free pages, a buddy system.

2026-12-26: all three are tested and measured, on the host and in a kernel booted by the loader of [first-light](https://github.com/DokaDev/first-light).

## Questions

- Which free page should be handed out next: the lowest one, the one freed last, or one from the smallest block that fits?
- What does each choice cost: time per request, memory for bookkeeping, memory lost to rounding up?
- After a long run, how much of the free memory is still in one piece? One 2 MiB page needs 512 free pages in a row, starting at a multiple of 2 MiB.
- Where does the bookkeeping live before there is an allocator to ask for memory?

Not looked at: more than one CPU, more than one memory node, blocks smaller than a page, moving pages that are in use.

## From reading

- Linux, FreeBSD and Redox use a buddy system for this. SerenityOS uses many small ones. ToaruOS uses a bitmap, xv6 a list.
- The list in xv6 needs no memory of its own: each free page holds the address of the next. It cannot answer a request for two pages in a row.
- The bitmap in ToaruOS costs 1 bit per page, 32 KiB per GiB. For several pages in a row it tries every page as a starting point.
- A buddy system finds the neighbour of a block by flipping one bit of its address, so joining two blocks needs no search.
- A name is no proof: the `BuddyAllocator` in the memory library of Redox keeps one byte per page and searches from the first free one. The buddy system is in the kernel itself.

Details and sources: [existing-allocators.md](docs/existing-allocators.md).

## From trying

- Mixed sizes decide it. For 1 to 512 pages in a row the bitmap looks at every free piece from the lowest one on and takes microseconds. The buddy system takes about 50 ns, because a list for each size names a block that fits.
- The buddy system pays with rounding. One page in six that is in use was not asked for, and close to full it refuses more requests than the bitmap.
- For single pages the list is the fastest and the simplest. It cannot serve anything else.
- Only the lowest-first order of the bitmap repairs memory after it was nearly full. With half of it freed again, 3 to 4 % of the free pages lie in free 2 MiB blocks for all three. After every page in use was replaced about 8 more times it is 93 % for the bitmap and still 4 % for the other two: they hand out again what was freed last, or what fits best, so the pages in use stay where they are.
- The first version of the measurement stopped too early to see that.
- With many small holes the picture changes. The buddy system uses up the small pieces first and keeps the large ones for longer with single pages (at 90 % in use 96 % against 22 %), but with mixed sizes it ends below the bitmap (4 % against 25 %).
- Freeing is cheap for the bitmap, which only touches its bits. List and buddy system write into the freed page, which is often not in the cache on a large machine.
- The list writes to every free page at the start. That takes milliseconds instead of microseconds.
- A list alone cannot tell whether a freed page was handed out. One bit per page tells. The buddy system needs a second one to notice that half a block is freed.
- Links in free pages can be overwritten by a write after the free. List and buddy system compare a link with the bits before they use it, so a page in use is not handed out again. Not noticed: a link of the buddy system that is changed to name its own block. The blocks behind it are lost.
- In the booted kernel each method hands out every page of the map once, the kernel writes to all of them, and takes them back. On the same map the kernel and the host get the same pages, refusals and losses. The times are close too.
- What decides the time of a free in list and buddy system is how the memory is mapped, because they write into the page. With 90 % in use a free takes 23 to 47 ns with 2 MiB pages and 77 to 144 ns with 4 KiB pages. The bitmap does not care.
- Without KVM the firmware puts one border in the memory map 504 KiB higher. With mixed sizes and 99 % in use that alone changes the share of free 2 MiB blocks from 48 to 19 % for the buddy system and from 14 to 0 % for the bitmap. Shares of a nearly full memory say little on their own.
- 94 single mistakes were put into the buddy system, the shared bookkeeping, the bitmap and the list. The first version of the tests missed 8 of them, all in the buddy system: 6 around the links and the heads of the lists, 1 in the bits behind the last word, 1 in the order at the start. Now all 94 are noticed.

What was asked, how it was measured and what was decided on the way: [plan.md](docs/plan.md).

## Measurements

Memory map of a virtual machine with 5 GiB, cut to its lowest 2.25 GiB of usable memory. Times in ns: median / 1 % take longer than. Run on the host, in a virtual machine with other work on it. The same measurement done twice differs by up to 20 ns in the medians of the single pages.

Single pages:

| | bitmap | list | buddy system |
|---|---:|---:|---:|
| allocate, 50 % in use | 59 / 973 | 17 / 29 | 29 / 46 |
| allocate, 99 % in use | 91 / 1645 | 17 / 111 | 29 / 144 |
| free, 50 % in use | 19 / 23 | 41 / 208 | 60 / 229 |
| free, 99 % in use | 19 / 26 | 117 / 351 | 127 / 356 |
| free pages in free 2 MiB blocks: 99 % in use, then 50 % | 3.5 % | 3.5 % | 3.6 % |
| the same after every page in use was replaced about 8 times | 93.4 % | 3.5 % | 3.6 % |

Mixed sizes, 1 to 512 pages, small ones more often. The list serves none of them but the single pages:

| | bitmap | buddy system |
|---|---:|---:|
| allocate, 50 % in use | 2657 / 10775 | 47 / 119 |
| allocate, 99 % in use | 6092 / 20894 | 43 / 175 |
| free, 50 % in use | 26 / 54 | 65 / 228 |
| refused, 99 % in use | 336 of 12800 | 899 of 12800 |
| pages in use that nobody asked for, 50 % in use | 0 | 17 % |

Without requests:

| | bitmap | list | buddy system |
|---|---:|---:|---:|
| from the memory map to the first page | 12 µs | 7.4 ms | 23 to 33 µs |
| bookkeeping per GiB | 34 KiB | 34 KiB | 66 KiB |

The same requests in the booted kernel and on the host, both with the map of that kernel (183 MiB usable). Median in ns at 90 % in use, lowest and highest of 4 boots and of 3 runs each on the host:

| | kernel | host, 2 MiB pages | host, 4 KiB pages |
|---|---:|---:|---:|
| bitmap, allocate one page | 35 to 36 | 33 | 33 |
| list, allocate one page | 15 to 17 | 17 | 17 |
| buddy system, allocate one page | 25 to 26 | 29 to 33 | 29 |
| bitmap, free one page | 18 to 19 | 19 | 19 |
| list, free one page | 28 to 32 | 23 to 26 | 77 to 124 |
| buddy system, free one page | 41 to 47 | 37 to 43 | 104 to 144 |
| bitmap, allocate mixed sizes | 663 to 683 | 645 to 653 | 638 to 668 |
| buddy system, allocate mixed sizes | 41 to 43 | 41 to 45 | 41 to 42 |

Tables of one boot: [measurements-kernel.md](docs/measurements-kernel.md). All tables of the host, also for 256 MiB and for a map with many holes: [measurements.md](docs/measurements.md).

## Open

- The slowest 1 % of the single page requests to the bitmap take 250 ns in the kernel and 160 ns on the host. Not explained.
- The kernel ran in QEMU, on a machine that is virtual itself. Real hardware was not tried.
- The buddy system could take the lowest block instead of the one freed last. What that costs, and whether it repairs memory as the bitmap does, was not tried.
- Linux puts a list of single pages per CPU in front of its buddy system. Not tried, only one CPU was looked at.
- Real programs do not ask at random. The requests here are made up.

## To repeat

Needs podman and make. `make check` runs the tests, `make measure` prints the tables, `make boot` starts the kernel in QEMU.

GPL-2.0-or-later.
