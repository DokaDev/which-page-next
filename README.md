# which-page-next

Research notes: how a kernel hands out physical memory in 4 KiB pages and takes it back, x86_64.
Three methods are to be built and compared: a bitmap, a list of free pages, a buddy system.

2026-12-26: bitmap and list are tested and measured, the results are not written up yet. The buddy system is missing.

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

## To try

What is asked, the limits, and how it is measured: [plan.md](docs/plan.md).

## To repeat

Needs podman and make. `make check` runs the tests, `make measure` prints the tables, `make boot` starts the kernel in QEMU.

## Open

Everything under Questions.

GPL-2.0-or-later.
