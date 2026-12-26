# Measurements in the kernel

Output of `make boot` at commit 5087f18 on 2026-12-26: QEMU with KVM and 256 MiB, 64 MiB of them for the tables of the kernel itself. How it is measured: [plan.md](plan.md#measurements).

Memory map and checks:

```
REGION base=0x000000000000 length=0x0000000a0000 kind=1 Usable
REGION base=0x000000100000 length=0x000000700000 kind=1 Usable
REGION base=0x000000800000 length=0x000000008000 kind=5 AcpiNvs
REGION base=0x000000808000 length=0x000000003000 kind=1 Usable
REGION base=0x00000080b000 length=0x000000001000 kind=5 AcpiNvs
REGION base=0x00000080c000 length=0x000000005000 kind=1 Usable
REGION base=0x000000811000 length=0x0000000ef000 kind=5 AcpiNvs
REGION base=0x000000900000 length=0x0000075ab000 kind=1 Usable
REGION base=0x000007eab000 length=0x000004033000 kind=3 Kernel
REGION base=0x00000bede000 length=0x0000021e6000 kind=1 Usable
REGION base=0x00000e0c4000 length=0x0000002b3000 kind=2 BootloaderReclaimable
REGION base=0x00000e377000 length=0x000000682000 kind=1 Usable
REGION base=0x00000e9f9000 length=0x000000002000 kind=2 BootloaderReclaimable
REGION base=0x00000e9fb000 length=0x000000006000 kind=1 Usable
REGION base=0x00000ea01000 length=0x000000001000 kind=2 BootloaderReclaimable
REGION base=0x00000ea02000 length=0x00000033d000 kind=1 Usable
REGION base=0x00000ed3f000 length=0x0000000c1000 kind=6 EfiRuntime
REGION base=0x00000ee00000 length=0x000000aed000 kind=1 Usable
REGION base=0x00000f8ed000 length=0x000000200000 kind=6 EfiRuntime
REGION base=0x00000faed000 length=0x000000080000 kind=0 Reserved
REGION base=0x00000fb6d000 length=0x000000012000 kind=4 AcpiReclaimable
REGION base=0x00000fb7f000 length=0x000000080000 kind=5 AcpiNvs
REGION base=0x00000fbff000 length=0x0000002b3000 kind=1 Usable
REGION base=0x00000feb2000 length=0x000000004000 kind=0 Reserved
REGION base=0x00000feb6000 length=0x000000002000 kind=5 AcpiNvs
REGION base=0x00000feb8000 length=0x000000034000 kind=1 Usable
REGION base=0x00000feec000 length=0x000000084000 kind=6 EfiRuntime
REGION base=0x00000ff70000 length=0x000000090000 kind=5 AcpiNvs
REGION base=0x0000e0000000 length=0x000010000000 kind=0 Reserved
REGION base=0x0000feffc000 length=0x000000004000 kind=0 Reserved
REGION base=0x0000ffc00000 length=0x000000400000 kind=0 Reserved
REGION base=0x00fd00000000 length=0x000300000000 kind=0 Reserved
MEMMAP entries=32 usable_kib=187208
CHECK method=bitmap pages=46799 bookkeeping=2 ok
CHECK method=list pages=46799 bookkeeping=2 ok
CHECK method=buddy pages=46797 bookkeeping=4 ok
```

## Start

| map    | method | first page after | measured again | bookkeeping |     per GiB |
|--------|--------|-----------------:|---------------:|------------:|------------:|
| kernel | bitmap |           1.7 µs |         1.7 µs |     2 pages | 45884 bytes |
| kernel | list   |         547.1 µs |       520.8 µs |     2 pages | 45884 bytes |
| kernel | buddy  |           4.0 µs |         2.7 µs |     4 pages | 91769 bytes |

## Time per request in ns, single pages: median / 1 % take longer than

| request | map    | method |    10 % |     50 % |     90 % |     99 % | 50 % again |
|---------|--------|--------|--------:|---------:|---------:|---------:|-----------:|
| alloc   | kernel | bitmap | 31 / 51 | 33 / 143 | 37 / 246 | 38 / 266 |   31 / 121 |
| alloc   | kernel | list   | 16 / 65 |  17 / 60 | 17 / 112 |  16 / 87 |    17 / 99 |
| alloc   | kernel | buddy  | 26 / 45 |  26 / 47 |  26 / 79 |  26 / 48 |   27 / 187 |
| free    | kernel | bitmap | 17 / 21 |  17 / 22 |  17 / 22 |  17 / 22 |    17 / 21 |
| free    | kernel | list   | 24 / 48 |  27 / 70 | 33 / 132 | 34 / 120 |   31 / 135 |
| free    | kernel | buddy  | 38 / 64 | 41 / 110 | 42 / 116 | 43 / 117 |   43 / 563 |

## Time per request in ns, mixed sizes: median / 1 % take longer than

| request | map    | method |      10 % |       50 % |       90 % |       99 % | 50 % again |
|---------|--------|--------|----------:|-----------:|-----------:|-----------:|-----------:|
| alloc   | kernel | bitmap | 160 / 626 | 442 / 1669 | 721 / 2719 | 760 / 2781 | 457 / 1663 |
| alloc   | kernel | list   |   15 / 21 |    15 / 21 |    15 / 21 |    15 / 21 |    15 / 21 |
| alloc   | kernel | buddy  |   48 / 85 |   47 / 147 |   43 / 156 |   42 / 143 |   47 / 147 |
| free    | kernel | bitmap |   27 / 52 |    28 / 55 |    28 / 59 |    27 / 57 |    28 / 54 |
| free    | kernel | list   |   21 / 22 |    21 / 30 |    21 / 28 |    21 / 26 |    21 / 29 |
| free    | kernel | buddy  |  52 / 125 |   56 / 147 |   56 / 140 |   57 / 142 |   57 / 156 |

## Time per request in ns, short lifetimes: median / 1 % take longer than

| request | map    | method |    10 % |    50 % |    90 % |    99 % | 50 % again |
|---------|--------|--------|--------:|--------:|--------:|--------:|-----------:|
| alloc   | kernel | bitmap | 26 / 45 | 27 / 45 | 26 / 46 | 25 / 46 |    27 / 48 |
| alloc   | kernel | list   | 15 / 29 | 15 / 26 | 15 / 27 | 16 / 27 |    15 / 23 |
| alloc   | kernel | buddy  | 27 / 42 | 27 / 43 | 27 / 43 | 26 / 42 |    28 / 43 |
| free    | kernel | bitmap | 18 / 24 | 18 / 22 | 18 / 23 | 18 / 24 |    19 / 25 |
| free    | kernel | list   | 21 / 28 | 21 / 24 | 21 / 27 | 21 / 32 |    21 / 27 |
| free    | kernel | buddy  | 31 / 89 | 31 / 93 | 31 / 91 | 31 / 99 |    32 / 94 |

## Free pages that lie in free blocks of 2 MiB, in %

| run             | map    | method | start | 10 % | 50 % | 90 % | 99 % | 50 % again | 50 % later |
|-----------------|--------|--------|------:|-----:|-----:|-----:|-----:|-----------:|-----------:|
| single pages    | kernel | bitmap |  93.0 | 92.8 | 88.0 | 61.6 | 61.9 |        2.2 |       81.8 |
| single pages    | kernel | list   |  93.0 | 92.8 | 88.0 | 61.6 | 61.9 |        2.2 |        2.2 |
| single pages    | kernel | buddy  |  93.0 | 98.9 | 98.8 | 92.4 | 62.1 |        2.2 |        2.2 |
| mixed sizes     | kernel | bitmap |  93.0 | 87.7 | 66.0 |  5.7 |  6.8 |       68.6 |       65.4 |
| mixed sizes     | kernel | list   |  93.0 | 93.0 | 93.0 | 93.0 | 93.1 |       93.1 |       93.0 |
| mixed sizes     | kernel | buddy  |  93.0 | 94.8 | 90.3 | 28.2 | 10.8 |       91.6 |       84.3 |
| short lifetimes | kernel | bitmap |  93.0 | 92.8 | 88.2 | 60.8 |  0.0 |       45.6 |       45.1 |
| short lifetimes | kernel | list   |  93.0 | 92.8 | 88.2 | 60.8 |  0.0 |       41.2 |       40.8 |
| short lifetimes | kernel | buddy  |  93.0 | 98.8 | 99.0 | 91.3 | 58.3 |       52.1 |       51.6 |

## Refused requests for pages (pages in use after them), rows without any left out

| run         | map    | method |                10 % |                50 % |                90 % |                99 % |          50 % again |
|-------------|--------|--------|--------------------:|--------------------:|--------------------:|--------------------:|--------------------:|
| mixed sizes | kernel | bitmap |    0 of 10056 (9 %) |   0 of 10231 (49 %) | 193 of 10320 (81 %) | 373 of 10229 (84 %) |   0 of 10092 (49 %) |
| mixed sizes | kernel | list   | 9072 of 10056 (0 %) | 9253 of 10231 (0 %) | 9301 of 10320 (0 %) | 9156 of 10229 (0 %) | 9071 of 10092 (0 %) |
| mixed sizes | kernel | buddy  |   0 of 10056 (10 %) |   0 of 10231 (58 %) | 374 of 10320 (92 %) | 606 of 10229 (90 %) |   0 of 10092 (58 %) |

## Pages lost to rounding, of the pages in use, rows without any left out

| run         | map    | method |        10 % |          50 % |          90 % |          99 % |    50 % again |
|-------------|--------|--------|------------:|--------------:|--------------:|--------------:|--------------:|
| mixed sizes | kernel | buddy  | 507 of 4685 | 4224 of 26963 | 7348 of 43170 | 6175 of 42046 | 4305 of 27233 |

## Average time per request in ns: from single times / from all requests together

| run             | map    | method |      10 % |      50 % |      90 % |      99 % | 50 % again |
|-----------------|--------|--------|----------:|----------:|----------:|----------:|-----------:|
| single pages    | kernel | bitmap |   24 / 26 |   31 / 33 |   38 / 40 |   40 / 42 |    29 / 30 |
| single pages    | kernel | list   |   22 / 18 |   23 / 25 |   28 / 35 |   28 / 40 |    27 / 35 |
| single pages    | kernel | buddy  |   32 / 35 |   35 / 55 |   36 / 70 |   36 / 62 |    57 / 77 |
| mixed sizes     | kernel | bitmap | 114 / 119 | 293 / 307 | 467 / 472 | 490 / 498 |  294 / 316 |
| mixed sizes     | kernel | list   |   18 / 19 |   18 / 20 |   18 / 19 |   18 / 19 |    18 / 20 |
| mixed sizes     | kernel | buddy  |   52 / 55 |   54 / 58 |   53 / 57 |   53 / 55 |    56 / 60 |
| short lifetimes | kernel | bitmap |   23 / 28 |   23 / 28 |   23 / 27 |   22 / 28 |    23 / 31 |
| short lifetimes | kernel | list   |   19 / 17 |   18 / 18 |   19 / 18 |   19 / 17 |    18 / 19 |
| short lifetimes | kernel | buddy  |   30 / 34 |   30 / 32 |   29 / 33 |   30 / 34 |    30 / 34 |

## Two measurements apart, in ns: medians / slowest 1 %

| run             | map    | method |       10 % |         50 % |         90 % |         99 % |   50 % again |
|-----------------|--------|--------|-----------:|-------------:|-------------:|-------------:|-------------:|
| single pages    | kernel | bitmap |  0.1 / 0.1 |    0.0 / 2.0 |    0.2 / 3.9 |    2.1 / 4.1 |    0.1 / 0.1 |
| single pages    | kernel | list   | 2.0 / 32.0 |   0.0 / 26.0 |   3.8 / 13.8 |   5.4 / 51.8 |   0.3 / 39.9 |
| single pages    | kernel | buddy  |  1.8 / 3.8 |   3.8 / 89.9 |   1.8 / 73.9 |   3.9 / 43.9 |   0.2 / 37.9 |
| mixed sizes     | kernel | bitmap | 9.3 / 31.4 | 39.4 / 173.6 | 89.4 / 373.9 | 71.5 / 378.1 | 37.4 / 133.6 |
| mixed sizes     | kernel | list   |  0.1 / 1.9 |    0.2 / 1.9 |    0.1 / 2.1 |    0.1 / 1.9 |    0.2 / 0.2 |
| mixed sizes     | kernel | buddy  |  1.7 / 3.7 |    1.8 / 8.2 |    1.7 / 5.7 |    3.7 / 9.7 |    0.2 / 7.8 |
| short lifetimes | kernel | bitmap |  1.9 / 1.7 |    1.9 / 1.9 |    1.8 / 3.9 |    1.8 / 1.9 |    0.1 / 2.0 |
| short lifetimes | kernel | list   |  0.2 / 3.9 |    0.2 / 6.1 |    0.2 / 0.2 |    1.8 / 3.8 |    0.2 / 0.2 |
| short lifetimes | kernel | buddy  |  0.1 / 1.9 |    0.1 / 4.0 |    0.0 / 4.0 |   1.9 / 11.9 |   1.9 / 10.0 |
