# Plan

## Input

The memory map of [first-light](https://github.com/DokaDev/first-light/blob/main/docs/boot-info.md#3-memoryregion-24-bytes-8-byte-aligned): sorted ranges, 4 KiB aligned, not overlapping, each with a kind. Only the kind Usable is handed out at first.

- Page 0 is never handed out. Address 0 is needed as "nothing".
- Memory has holes. A 5 GiB machine in QEMU reports about 30 ranges.
- BootloaderReclaimable memory may be added later, when nothing of the loader is needed any more. So ranges must be addable after the start.

## What each method must offer

| Operation | Meaning |
|---|---|
| start | takes the memory map, takes the memory for its own bookkeeping out of it |
| allocate `n` pages | consecutive pages, start aligned to a given power of two, or "none left" |
| free `n` pages | the same start and `n` as when they were handed out |
| add a range | memory that becomes usable later |

Freeing a page that is free, or that was never handed out, must be reported and not change anything.

The list can only serve `n` = 1. That is recorded as a refusal, not worked around.

## Measurements

| What | How |
|---|---|
| Time per request | median and slowest 1 %, with 10, 50, 90 and 99 % of memory in use |
| Time to start | from the memory map to the first page |
| Bookkeeping | bytes per GiB |
| Lost to rounding | pages handed out minus pages asked for |
| Free memory in one piece | share of the free pages that lies in free, aligned 2 MiB blocks, after a long run |

Runs, all from a fixed random seed so that every method gets the same requests:

- single pages only, random lifetimes
- mixed sizes, 1 to 512 pages, small ones more often
- mostly short lifetimes with a few pages that are never freed

## Checks

- A slow and obvious model, one entry per page, runs beside each method: no page is handed out twice, none from outside the usable ranges, and after freeing everything all pages are there again.
- Mistakes are put in on purpose, one at a time, to see whether the checks notice.
- At the end the same code runs in a kernel started by the loader of first-light, on the memory map of that machine.
