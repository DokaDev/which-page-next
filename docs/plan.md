# Plan

## Input

The memory map of [uefi-elf-loader](https://github.com/DokaDev/uefi-elf-loader/blob/main/docs/boot-info.md#3-memoryregion-24-bytes-8-byte-aligned): sorted ranges, 4 KiB aligned, not overlapping, each with a kind. Only the kind Usable is handed out at first.

- Page 0 is never handed out. Address 0 is needed as "nothing".
- Memory has holes. A 5 GiB machine in QEMU reports about 30 ranges.
- BootloaderReclaimable and AcpiReclaimable memory may be added later, when nothing in it is needed any more.
- A map that breaks the rules is refused as a whole. Repairing it could hand out memory that is in use.

## What each method must offer

| Operation | Meaning |
|---|---|
| start | takes the memory map, takes the memory for its own bookkeeping out of it |
| allocate `n` pages | consecutive pages, start aligned to a given power of two, or "none left". The answer is the range really taken, which is larger if the method rounds up |
| free a range | the range as it was returned |
| add a range | a whole entry of the map that becomes usable later. Its bookkeeping is reserved at the start, so adding needs no memory |

Freeing a page that is free, or that was never handed out, must be reported and not change anything.

The list can only serve `n` = 1 without an alignment. That is recorded as a refusal, not worked around: to find an aligned page it would have to read one page of memory per step.

A list alone cannot tell whether a freed page was handed out, except by walking the whole list. It gets one bit per page for that, the same as the bitmap. xv6 does without the bit and does not notice.

## Measurements

| What | How |
|---|---|
| Time per request | median and slowest 1 %, with 10, 50, 90 and 99 % of memory in use |
| Time to start | from the memory map to the first page |
| Bookkeeping | bytes per GiB |
| Lost to rounding | pages handed out minus pages asked for |
| Free memory in one piece | share of the free pages that lies in free, aligned 2 MiB blocks, after a long run. The run goes on until every page in use was replaced about 8 times: right after memory was nearly full and half of it was freed, bitmap and list look the same |

Runs, all from a fixed random seed so that every method gets the same requests:

- single pages only, random lifetimes
- mixed sizes, 1 to 512 pages, small ones more often
- mostly short lifetimes with a few pages that are never freed

Three memory maps: two from real starts with 256 MiB and 5 GiB, and one with 253 pieces and small holes between them. The 5 GiB map is cut to its lowest 2.25 GiB of Usable memory, because the list writes to every free page and the container has 3 GB.

A request takes about as long as reading the clock. So the same requests are played in 10 rounds from the same start, the slower half of the rounds is dropped, and each request gets the average of its readings minus the cost of the clock. All of it is done twice, and the difference is printed.

Only one measurement runs at a time, and no build or virtual machine next to it. Each inner loop starts a cache line, so that the place where the compiler puts it does not count.

## Checks

- A slow and obvious model, one entry per page, runs beside each method: no page is handed out twice, none from outside the usable ranges, and after freeing everything all pages are there again.
- Mistakes are put in on purpose, one at a time, to see whether the checks notice.
- At the end the same code runs in a kernel started by the loader of uefi-elf-loader, on the memory map of that machine. `tools/boot.sh` boots it. The map depends on the size of the kernel file, so the methods are compared inside one and the same file.

## Decided while building

- Holes get no bits. One bitmap from address 0 to the last page is simpler, but costs 32 KiB per GiB of hole. Instead there is a table with 32 bytes per range and a search in it for each request.
- The bookkeeping is placed at the end of the highest range that is large enough. Low memory stays free for devices and for starting other CPUs.
- One bit per page does not show which pages were handed out together. The bitmap accepts a free of half a range.
- The list writes to every free page at the start, so all of the memory must be mapped by then. The bitmap touches only its bookkeeping.
- The link of the list lies in the free page itself. If somebody writes to a free page, it can point anywhere. Before a page is handed out its bit is checked, so a page in use is not handed out again.
- The largest block of the buddy system has 512 pages, 2 MiB. Each larger size adds a list and one more step to splitting and joining, and only helps requests for more than 512 pages. Those are refused.
- The buddy system does not store the size of a free block. Free blocks are always joined as far as possible, so one free bit per page shows where each of them starts and ends, and whether a buddy is free as a whole.
- Its second bit per page says that the page belongs to the same handed out block as the page before. With it a free of half a block, or of two blocks at once, is refused.
- Its lists are linked in both directions, in the first 16 bytes of each free block. A link is used only if it names a free block of exactly that size and that block links back. Checking that costs a search in the table of ranges for each link.
- The bookkeeping counts all pages as handed out at the start, and each method frees them itself. The buddy system needs that to join block by block.
