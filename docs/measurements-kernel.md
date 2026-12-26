# Measurements in the kernel

Output of `make boot` at commit dbf8bb6 on 2026-12-26: QEMU with KVM and 256 MiB, 64 MiB of them for the tables of the kernel itself. How it is measured: [plan.md](plan.md#measurements).

Memory map and checks:

```
REGION base=0x000000000000 length=0x0000000a0000 kind=1 Usable
REGION base=0x000000100000 length=0x000000700000 kind=1 Usable
REGION base=0x000000800000 length=0x000000008000 kind=5 AcpiNvs
REGION base=0x000000808000 length=0x000000003000 kind=1 Usable
REGION base=0x00000080b000 length=0x000000001000 kind=5 AcpiNvs
REGION base=0x00000080c000 length=0x000000005000 kind=1 Usable
REGION base=0x000000811000 length=0x0000000ef000 kind=5 AcpiNvs
REGION base=0x000000900000 length=0x0000075ae000 kind=1 Usable
REGION base=0x000007eae000 length=0x000004030000 kind=3 Kernel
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
MEMMAP entries=32 usable_kib=187220
CHECK method=bitmap pages=46802 bookkeeping=2 ok
CHECK method=list pages=46802 bookkeeping=2 ok
CHECK method=buddy pages=46800 bookkeeping=4 ok
```

## Start

| map    | method | first page after | measured again | bookkeeping |     per GiB |
|--------|--------|-----------------:|---------------:|------------:|------------:|
| kernel | bitmap |           1.4 µs |         1.6 µs |     2 pages | 45882 bytes |
| kernel | list   |         526.3 µs |       680.5 µs |     2 pages | 45882 bytes |
| kernel | buddy  |           2.7 µs |         2.7 µs |     4 pages | 91763 bytes |

## Time per request in ns, single pages: median / 1 % take longer than

| request | map    | method |    10 % |     50 % |     90 % |     99 % | 50 % again |
|---------|--------|--------|--------:|---------:|---------:|---------:|-----------:|
| alloc   | kernel | bitmap | 31 / 51 | 31 / 144 | 35 / 247 | 35 / 273 |   31 / 123 |
| alloc   | kernel | list   | 17 / 44 |  16 / 37 |  17 / 87 |  17 / 43 |    17 / 73 |
| alloc   | kernel | buddy  | 25 / 42 |  25 / 40 |  25 / 52 |  25 / 44 |   25 / 143 |
| free    | kernel | bitmap | 18 / 21 |  17 / 21 |  18 / 23 |  18 / 22 |    18 / 23 |
| free    | kernel | list   | 26 / 46 |  29 / 69 |  29 / 87 |  29 / 98 |    28 / 81 |
| free    | kernel | buddy  | 39 / 61 |  40 / 63 |  41 / 65 |  40 / 68 |   42 / 474 |

## Time per request in ns, mixed sizes: median / 1 % take longer than

| request | map    | method |      10 % |       50 % |       90 % |       99 % | 50 % again |
|---------|--------|--------|----------:|-----------:|-----------:|-----------:|-----------:|
| alloc   | kernel | bitmap | 154 / 595 | 416 / 1536 | 663 / 2333 | 731 / 2451 | 437 / 1526 |
| alloc   | kernel | list   |   15 / 21 |    15 / 21 |    15 / 21 |    15 / 21 |    15 / 21 |
| alloc   | kernel | buddy  |   45 / 78 |   46 / 149 |   42 / 115 |    41 / 89 |   46 / 113 |
| free    | kernel | bitmap |   26 / 49 |    27 / 53 |    27 / 54 |    25 / 51 |    27 / 52 |
| free    | kernel | list   |   19 / 22 |    19 / 25 |    19 / 25 |    19 / 24 |    19 / 26 |
| free    | kernel | buddy  |  50 / 119 |   56 / 144 |   55 / 136 |   52 / 134 |   53 / 145 |

## Time per request in ns, short lifetimes: median / 1 % take longer than

| request | map    | method |    10 % |    50 % |    90 % |    99 % | 50 % again |
|---------|--------|--------|--------:|--------:|--------:|--------:|-----------:|
| alloc   | kernel | bitmap | 25 / 43 | 24 / 43 | 24 / 43 | 24 / 45 |    25 / 46 |
| alloc   | kernel | list   | 15 / 28 | 16 / 55 | 15 / 26 | 15 / 21 |    15 / 26 |
| alloc   | kernel | buddy  | 26 / 41 | 26 / 43 | 27 / 42 | 25 / 38 |    26 / 43 |
| free    | kernel | bitmap | 19 / 22 | 18 / 22 | 18 / 22 | 18 / 22 |    19 / 22 |
| free    | kernel | list   | 19 / 27 | 19 / 28 | 19 / 25 | 19 / 28 |    19 / 27 |
| free    | kernel | buddy  | 32 / 88 | 32 / 93 | 30 / 91 | 29 / 91 |    30 / 84 |

## Free pages that lie in free blocks of 2 MiB, in %

| run             | map    | method | start | 10 % | 50 % | 90 % | 99 % | 50 % again | 50 % later |
|-----------------|--------|--------|------:|-----:|-----:|-----:|-----:|-----------:|-----------:|
| single pages    | kernel | bitmap |  93.0 | 92.8 | 88.0 | 61.6 | 62.1 |        2.2 |       79.6 |
| single pages    | kernel | list   |  93.0 | 92.8 | 88.0 | 61.6 | 62.1 |        2.2 |        2.2 |
| single pages    | kernel | buddy  |  93.0 | 98.9 | 98.8 | 92.4 | 62.3 |        2.2 |        2.2 |
| mixed sizes     | kernel | bitmap |  93.0 | 87.7 | 65.3 |  0.0 | 14.0 |       67.0 |       65.2 |
| mixed sizes     | kernel | list   |  93.0 | 93.0 | 93.0 | 93.1 | 93.1 |       93.0 |       93.0 |
| mixed sizes     | kernel | buddy  |  93.0 | 94.8 | 86.6 | 19.3 | 47.6 |       95.0 |       98.7 |
| short lifetimes | kernel | bitmap |  93.0 | 92.8 | 88.2 | 60.8 |  0.0 |       45.9 |       45.2 |
| short lifetimes | kernel | list   |  93.0 | 92.8 | 86.1 | 60.8 |  0.0 |       41.5 |       43.1 |
| short lifetimes | kernel | buddy  |  93.0 | 98.8 | 99.0 | 91.2 | 58.4 |       52.4 |       51.7 |

## Refused requests for pages (pages in use after them), rows without any left out

| run         | map    | method |                10 % |                50 % |                90 % |                99 % |          50 % again |
|-------------|--------|--------|--------------------:|--------------------:|--------------------:|--------------------:|--------------------:|
| mixed sizes | kernel | bitmap |    0 of 10056 (9 %) |   0 of 10223 (50 %) | 210 of 10321 (83 %) | 367 of 10207 (84 %) |   0 of 10089 (49 %) |
| mixed sizes | kernel | list   | 9072 of 10056 (0 %) | 9231 of 10223 (0 %) | 9291 of 10321 (0 %) | 9177 of 10207 (0 %) | 9131 of 10089 (0 %) |
| mixed sizes | kernel | buddy  |   0 of 10056 (10 %) |   0 of 10223 (61 %) | 377 of 10321 (94 %) | 633 of 10207 (95 %) |   0 of 10089 (60 %) |

## Pages lost to rounding, of the pages in use, rows without any left out

| run         | map    | method |        10 % |          50 % |          90 % |          99 % |    50 % again |
|-------------|--------|--------|------------:|--------------:|--------------:|--------------:|--------------:|
| mixed sizes | kernel | buddy  | 507 of 4685 | 5203 of 28468 | 7086 of 44146 | 6931 of 44648 | 4838 of 27939 |

## Average time per request in ns: from single times / from all requests together

| run             | map    | method |      10 % |      50 % |      90 % |      99 % | 50 % again |
|-----------------|--------|--------|----------:|----------:|----------:|----------:|-----------:|
| single pages    | kernel | bitmap |   24 / 25 |   31 / 33 |   39 / 41 |   40 / 44 |    29 / 30 |
| single pages    | kernel | list   |   22 / 17 |   23 / 28 |   24 / 34 |   24 / 34 |    23 / 36 |
| single pages    | kernel | buddy  |   32 / 33 |   33 / 41 |   33 / 51 |   33 / 54 |    51 / 65 |
| mixed sizes     | kernel | bitmap | 109 / 115 | 268 / 288 | 410 / 416 | 448 / 475 |  274 / 283 |
| mixed sizes     | kernel | list   |   17 / 16 |   17 / 16 |   17 / 16 |   17 / 16 |    17 / 16 |
| mixed sizes     | kernel | buddy  |   50 / 53 |   54 / 56 |   51 / 54 |   50 / 51 |    52 / 56 |
| short lifetimes | kernel | bitmap |   22 / 22 |   22 / 21 |   22 / 21 |   22 / 20 |    22 / 21 |
| short lifetimes | kernel | list   |   18 / 16 |   18 / 17 |   18 / 16 |   17 / 16 |    18 / 17 |
| short lifetimes | kernel | buddy  |   29 / 32 |   30 / 34 |   29 / 33 |   28 / 33 |    29 / 32 |

## Two measurements apart, in ns: medians / slowest 1 %

| run             | map    | method |       10 % |       50 % |       90 % |       99 % | 50 % again |
|-----------------|--------|--------|-----------:|-----------:|-----------:|-----------:|-----------:|
| single pages    | kernel | bitmap |  1.9 / 0.1 |  0.0 / 2.0 |  1.9 / 4.0 |  1.5 / 2.0 |  1.9 / 3.9 |
| single pages    | kernel | list   | 1.9 / 13.6 | 3.8 / 15.9 | 3.9 / 32.0 | 3.8 / 53.8 | 1.9 / 12.2 |
| single pages    | kernel | buddy  |  0.1 / 1.9 |  2.0 / 1.9 |  0.1 / 9.9 |  1.7 / 9.7 | 1.9 / 60.0 |
| mixed sizes     | kernel | bitmap |  1.9 / 9.9 | 3.9 / 36.0 | 1.9 / 20.0 |  1.9 / 8.0 | 2.1 / 40.1 |
| mixed sizes     | kernel | list   |  0.2 / 1.8 |  0.1 / 0.1 |  0.1 / 0.1 |  0.1 / 2.1 |  0.1 / 2.1 |
| mixed sizes     | kernel | buddy  |  1.7 / 3.7 |  1.8 / 9.8 | 3.7 / 27.8 |  1.8 / 7.8 | 1.9 / 23.9 |
| short lifetimes | kernel | bitmap |  0.0 / 2.0 |  2.0 / 2.0 |  1.9 / 1.8 |  1.8 / 1.8 |  0.1 / 2.0 |
| short lifetimes | kernel | list   |  0.1 / 1.9 | 1.9 / 19.9 |  0.1 / 1.9 |  0.1 / 2.0 |  0.1 / 1.9 |
| short lifetimes | kernel | buddy  |  1.9 / 5.8 |  1.9 / 3.9 |  1.8 / 3.8 |  0.2 / 5.8 |  1.8 / 7.9 |
