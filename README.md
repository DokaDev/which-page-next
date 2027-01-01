# page-allocators

Research notes: how a kernel hands out physical memory in 4 KiB pages and takes it back, x86_64.
Three methods built and compared: a bitmap, a list of free pages, a buddy system.

2026-12-26: all three are tested and measured, on the host and in a kernel booted by the loader of [uefi-elf-loader](https://github.com/DokaDev/uefi-elf-loader).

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
- List and buddy system write into the page that is freed, so it matters how the memory is mapped. With 4 KiB pages instead of 2 MiB the median of a free grows by about 10 ns, and the slowest 1 % take 2 to 4 times as long (90 % in use). The bitmap does not care.
- Without KVM the firmware puts one border in the memory map 504 KiB higher. With mixed sizes and 99 % in use that alone changes the share of free 2 MiB blocks from 48 to 19 % for the buddy system and from 14 to 0 % for the bitmap. Shares of a nearly full memory say little on their own.
- 132 single mistakes were put into the code, one at a time: 68 in the buddy system, 31 in the list, 7 in the bitmap, 26 in what they share. The first version of the tests missed 8 of them, all in the buddy system: 6 around the links and the heads of the lists, 1 in the bits behind the last word, 1 in the order at the start. Now all are noticed.
- The search of the bitmap is a loop of 21 bytes. Where the compiler lays it across two cache lines, the slowest 1 % take 1.8 times as long (2851 instead of 1575 ns on the large map), with the same instructions. Now each inner loop starts a cache line. The option for aligning blocks did not do it: it leaves out blocks that the code before runs into.
- A first series overlapped in part with other measurements. The pages handed out were the same, but the median of a free with 4 KiB pages was 2 to 3 times as long. All times here were taken again, one run after the other.

What was asked, how it was measured and what was decided on the way: [plan.md](docs/plan.md).

## Measurements

Memory map of a virtual machine with 5 GiB, cut to its lowest 2.25 GiB of usable memory. Times in ns: median / 1 % take longer than. Run on the host, which is a virtual machine itself. Between two full runs the medians of the single pages differ by at most 2 ns for allocating and 14 ns for freeing. The slowest 1 % differ by up to 1.4 times in the bitmap and 2.7 times in the other two.

Single pages:

| | bitmap | list | buddy system |
|---|---:|---:|---:|
| allocate, 50 % in use | 60 / 928 | 17 / 54 | 29 / 39 |
| allocate, 99 % in use | 91 / 1630 | 17 / 121 | 29 / 120 |
| free, 50 % in use | 19 / 23 | 37 / 198 | 58 / 215 |
| free, 99 % in use | 19 / 25 | 91 / 287 | 116 / 326 |
| free pages in free 2 MiB blocks: 99 % in use, then 50 % | 3.5 % | 3.5 % | 3.6 % |
| the same after every page in use was replaced about 8 times | 93.4 % | 3.5 % | 3.6 % |

Mixed sizes, 1 to 512 pages, small ones more often. The list serves none of them but the single pages:

| | bitmap | buddy system |
|---|---:|---:|
| allocate, 50 % in use | 2583 / 10648 | 46 / 99 |
| allocate, 99 % in use | 5958 / 20274 | 42 / 157 |
| free, 50 % in use | 25 / 51 | 60 / 147 |
| refused, 99 % in use | 336 of 12800 | 899 of 12800 |
| pages in use that nobody asked for, 50 % in use | 0 | 17 % |

Without requests:

| | bitmap | list | buddy system |
|---|---:|---:|---:|
| from the memory map to the first page | 12 µs | 7.8 ms | 21 to 34 µs |
| bookkeeping per GiB | 34 KiB | 34 KiB | 66 KiB |

The same requests in the booted kernel and on the host, both with the map of that kernel (183 MiB usable). Median / 1 % take longer than, in ns at 90 % in use, lowest and highest of 3 runs each:

| | kernel | host, 2 MiB pages | host, 4 KiB pages |
|---|---:|---:|---:|
| bitmap, allocate one page | 37 / 246 to 249 | 33 to 34 / 149 to 158 | 33 to 35 / 155 to 184 |
| list, allocate one page | 15 to 17 / 35 to 112 | 17 / 49 to 89 | 17 / 57 to 110 |
| buddy system, allocate one page | 25 to 26 / 76 to 100 | 29 / 67 to 127 | 29 / 58 to 147 |
| bitmap, free one page | 17 / 21 to 23 | 19 / 21 to 25 | 19 to 20 / 22 to 26 |
| list, free one page | 29 to 33 / 47 to 132 | 29 to 31 / 55 to 64 | 38 to 49 / 169 to 269 |
| buddy system, free one page | 42 to 43 / 77 to 123 | 40 to 44 / 103 to 171 | 50 to 56 / 212 to 298 |
| bitmap, allocate mixed sizes | 674 to 721 / 2479 to 2719 | 641 to 655 / 2179 to 2289 | 634 to 637 / 2152 to 2153 |
| buddy system, allocate mixed sizes | 43 to 44 / 146 to 156 | 41 to 43 / 134 to 157 | 41 to 44 / 190 to 258 |

Tables of one boot: [measurements-kernel.md](docs/measurements-kernel.md). All tables of the host, also for 256 MiB and for a map with many holes: [measurements.md](docs/measurements.md).

## Open

- The slowest 1 % of the single page requests to the bitmap take about 250 ns in the kernel and 150 ns on the host. The loop has the same instructions and starts a cache line in both. Not explained.
- The kernel ran in QEMU, on a machine that is virtual itself. Real hardware was not tried.
- The buddy system could take the lowest block instead of the one freed last. What that costs, and whether it repairs memory as the bitmap does, was not tried.
- Linux puts a list of single pages per CPU in front of its buddy system. Not tried, only one CPU was looked at.
- Real programs do not ask at random. The requests here are made up.

## To repeat

Needs podman and make. `make check` runs the tests, `make measure` prints the tables, `make boot` starts the kernel in QEMU.

GPL-2.0-or-later.
