# Measurements

Output of `make measure` at commit a355d1d on 2026-12-26. How it is measured: [plan.md](plan.md#measurements).

- "5 GiB, cut" is the map of a machine with 5 GiB, cut to its lowest 2.25 GiB of usable memory.
- "50 % again" comes after 99 %. "50 % later" is the same after every page in use was replaced about 8 more times.
- The list serves single pages only. In the run with mixed sizes nearly all of its requests are refused and memory stays almost empty, so its times and shares there say nothing next to the others.

## Start

| map        | method | first page after | measured again | bookkeeping |      per GiB |
|------------|--------|-----------------:|---------------:|------------:|-------------:|
| 256 MiB    | bitmap |           1.5 µs |         1.5 µs |     3 pages |  50921 bytes |
| 256 MiB    | list   |         809.8 µs |       776.9 µs |     3 pages |  50921 bytes |
| 256 MiB    | buddy  |           3.0 µs |         3.0 µs |     5 pages |  84869 bytes |
| holes      | bitmap |           5.5 µs |         3.3 µs |     4 pages |  67895 bytes |
| holes      | list   |         789.1 µs |       836.6 µs |     4 pages |  67895 bytes |
| holes      | buddy  |          23.1 µs |        22.5 µs |     6 pages | 101842 bytes |
| 5 GiB, cut | bitmap |          11.6 µs |        11.6 µs |    19 pages |  34588 bytes |
| 5 GiB, cut | list   |        7390.6 µs |      7380.8 µs |    19 pages |  34588 bytes |
| 5 GiB, cut | buddy  |          33.3 µs |        23.2 µs |    37 pages |  67356 bytes |

## Time per request in ns, single pages: median / 1 % take longer than

| request | map        | method |     10 % |     50 % |      90 % |      99 % | 50 % again |
|---------|------------|--------|---------:|---------:|----------:|----------:|-----------:|
| alloc   | 256 MiB    | bitmap |  31 / 48 | 35 / 117 |  37 / 192 |  37 / 214 |   31 / 103 |
| alloc   | 256 MiB    | list   |  19 / 37 |  19 / 30 |   19 / 29 |   19 / 56 |    19 / 37 |
| alloc   | 256 MiB    | buddy  |  31 / 62 |  32 / 74 |   33 / 91 |  32 / 120 |   32 / 237 |
| alloc   | holes      | bitmap |  37 / 52 | 41 / 126 |  41 / 209 |  43 / 247 |   38 / 119 |
| alloc   | holes      | list   |  25 / 47 |  25 / 46 |   25 / 49 |   24 / 60 |    25 / 48 |
| alloc   | holes      | buddy  |  35 / 57 |  35 / 64 |   35 / 60 |   35 / 78 |   37 / 212 |
| alloc   | 5 GiB, cut | bitmap | 35 / 198 | 59 / 973 | 89 / 1588 | 91 / 1645 |   29 / 729 |
| alloc   | 5 GiB, cut | list   |  17 / 25 |  17 / 29 |  17 / 103 |  17 / 111 |    17 / 49 |
| alloc   | 5 GiB, cut | buddy  |  29 / 44 |  29 / 46 |   29 / 63 |  29 / 144 |   31 / 387 |
| free    | 256 MiB    | bitmap |  21 / 23 |  21 / 29 |   21 / 27 |   21 / 26 |    21 / 29 |
| free    | 256 MiB    | list   |  22 / 42 |  30 / 70 |   31 / 84 |   32 / 99 |   32 / 102 |
| free    | 256 MiB    | buddy  |  32 / 77 | 42 / 156 |  47 / 184 |  48 / 204 |   48 / 694 |
| free    | holes      | bitmap |  25 / 31 |  25 / 31 |   25 / 31 |   25 / 33 |    26 / 34 |
| free    | holes      | list   |  32 / 54 |  39 / 76 |  41 / 106 |   40 / 94 |    41 / 99 |
| free    | holes      | buddy  |  44 / 80 | 50 / 114 |  49 / 136 |  51 / 156 |   52 / 655 |
| free    | 5 GiB, cut | bitmap |  19 / 22 |  19 / 23 |   19 / 23 |   19 / 26 |    19 / 29 |
| free    | 5 GiB, cut | list   |  31 / 65 | 41 / 208 | 115 / 343 | 117 / 351 |  110 / 340 |
| free    | 5 GiB, cut | buddy  | 42 / 133 | 60 / 229 | 121 / 350 | 127 / 356 | 140 / 1110 |

## Time per request in ns, mixed sizes: median / 1 % take longer than

| request | map        | method |       10 % |         50 % |         90 % |         99 % |   50 % again |
|---------|------------|--------|-----------:|-------------:|-------------:|-------------:|-------------:|
| alloc   | 256 MiB    | bitmap |  191 / 679 |   595 / 1908 |   923 / 3008 |  1022 / 3268 |   604 / 1963 |
| alloc   | 256 MiB    | list   |    19 / 27 |      19 / 24 |      19 / 31 |      19 / 25 |      19 / 25 |
| alloc   | 256 MiB    | buddy  |    44 / 83 |     45 / 123 |     42 / 114 |     41 / 112 |     45 / 127 |
| alloc   | holes      | bitmap | 256 / 1537 |   828 / 6231 |  1297 / 8517 |  1483 / 8608 |   855 / 6353 |
| alloc   | holes      | list   |    24 / 40 |      24 / 40 |      23 / 36 |      24 / 31 |      24 / 36 |
| alloc   | holes      | buddy  |    51 / 82 |      51 / 95 |      45 / 96 |      44 / 81 |      51 / 82 |
| alloc   | 5 GiB, cut | bitmap | 825 / 2665 | 2657 / 10775 | 5149 / 19092 | 6092 / 20894 | 3342 / 10509 |
| alloc   | 5 GiB, cut | list   |    17 / 23 |      17 / 31 |      17 / 21 |      17 / 22 |      17 / 22 |
| alloc   | 5 GiB, cut | buddy  |   45 / 141 |     47 / 119 |     44 / 153 |     43 / 175 |     47 / 146 |
| free    | 256 MiB    | bitmap |    27 / 51 |      27 / 54 |      27 / 55 |      27 / 54 |      27 / 53 |
| free    | 256 MiB    | list   |    23 / 30 |      22 / 30 |      21 / 30 |      22 / 29 |      23 / 35 |
| free    | 256 MiB    | buddy  |   48 / 126 |     52 / 128 |     53 / 126 |     53 / 123 |     53 / 134 |
| free    | holes      | bitmap |    31 / 57 |      32 / 63 |      32 / 66 |      32 / 63 |      32 / 64 |
| free    | holes      | list   |    27 / 38 |      29 / 42 |      31 / 42 |      30 / 47 |      29 / 50 |
| free    | holes      | buddy  |    53 / 88 |      55 / 96 |      53 / 92 |      52 / 93 |      54 / 90 |
| free    | 5 GiB, cut | bitmap |    25 / 51 |      26 / 54 |      26 / 58 |      27 / 58 |     25 / 124 |
| free    | 5 GiB, cut | list   |    20 / 23 |      20 / 26 |      19 / 25 |      19 / 26 |      19 / 24 |
| free    | 5 GiB, cut | buddy  |   54 / 134 |     65 / 228 |     73 / 320 |     71 / 322 |     69 / 381 |

## Time per request in ns, short lifetimes: median / 1 % take longer than

| request | map        | method |     10 % |     50 % |     90 % |     99 % | 50 % again |
|---------|------------|--------|---------:|---------:|---------:|---------:|-----------:|
| alloc   | 256 MiB    | bitmap |  27 / 41 |  27 / 40 |  27 / 41 |  27 / 42 |    27 / 41 |
| alloc   | 256 MiB    | list   |  20 / 34 |  19 / 25 |  19 / 74 | 20 / 102 |    20 / 27 |
| alloc   | 256 MiB    | buddy  |  31 / 39 |  31 / 40 |  31 / 42 |  31 / 40 |    31 / 41 |
| alloc   | holes      | bitmap |  32 / 47 |  32 / 49 |  33 / 50 |  33 / 51 |    33 / 49 |
| alloc   | holes      | list   |  26 / 63 |  26 / 52 |  28 / 95 | 27 / 113 |    26 / 56 |
| alloc   | holes      | buddy  |  38 / 50 |  36 / 50 |  37 / 51 |  36 / 47 |    36 / 51 |
| alloc   | 5 GiB, cut | bitmap |  25 / 39 |  25 / 39 |  27 / 43 |  27 / 43 |    25 / 41 |
| alloc   | 5 GiB, cut | list   |  17 / 22 |  17 / 23 |  17 / 22 |  17 / 25 |    17 / 23 |
| alloc   | 5 GiB, cut | buddy  |  30 / 42 |  30 / 44 |  30 / 38 |  29 / 43 |    30 / 53 |
| free    | 256 MiB    | bitmap |  21 / 23 |  21 / 23 |  21 / 23 |  21 / 23 |    21 / 23 |
| free    | 256 MiB    | list   |  22 / 29 |  22 / 28 |  22 / 36 |  22 / 42 |    22 / 29 |
| free    | 256 MiB    | buddy  |  29 / 86 |  31 / 86 |  29 / 84 |  29 / 85 |    31 / 85 |
| free    | holes      | bitmap |  26 / 31 |  26 / 34 |  27 / 32 |  27 / 33 |    26 / 31 |
| free    | holes      | list   |  31 / 57 |  32 / 60 |  39 / 69 |  38 / 68 |    32 / 61 |
| free    | holes      | buddy  | 38 / 108 | 36 / 106 | 37 / 103 | 37 / 103 |   36 / 103 |
| free    | 5 GiB, cut | bitmap |  19 / 23 |  19 / 21 |  19 / 22 |  19 / 23 |    19 / 23 |
| free    | 5 GiB, cut | list   |  20 / 25 |  19 / 29 |  19 / 25 |  19 / 24 |    19 / 24 |
| free    | 5 GiB, cut | buddy  |  30 / 82 |  29 / 90 |  30 / 78 |  31 / 82 |    32 / 72 |

## Free pages that lie in free blocks of 2 MiB, in %

| run             | map        | method | start | 10 % | 50 % | 90 % | 99 % | 50 % again | 50 % later |
|-----------------|------------|--------|------:|-----:|-----:|-----:|-----:|-----------:|-----------:|
| single pages    | 256 MiB    | bitmap |  95.5 | 95.4 | 92.1 | 59.1 | 45.0 |        1.6 |       89.4 |
| single pages    | 256 MiB    | list   |  95.5 | 95.4 | 92.1 | 59.1 | 45.0 |        1.6 |        1.6 |
| single pages    | 256 MiB    | buddy  |  95.5 | 99.8 | 98.5 | 96.1 | 90.2 |        3.2 |        3.2 |
| single pages    | holes      | bitmap |  41.3 | 41.0 | 44.5 | 22.2 |  0.0 |        0.0 |       44.7 |
| single pages    | holes      | list   |  41.3 | 41.0 | 44.5 | 22.2 |  0.0 |        0.0 |        0.0 |
| single pages    | holes      | buddy  |  41.3 | 45.5 | 81.0 | 96.1 | 90.2 |        3.2 |        3.2 |
| single pages    | 5 GiB, cut | bitmap |  99.7 | 99.7 | 99.4 | 99.3 | 89.2 |        3.5 |       93.4 |
| single pages    | 5 GiB, cut | list   |  99.7 | 99.7 | 99.4 | 99.3 | 89.2 |        3.5 |        3.5 |
| single pages    | 5 GiB, cut | buddy  |  99.7 | 99.9 | 99.9 | 99.3 | 93.8 |        3.6 |        3.6 |
| mixed sizes     | 256 MiB    | bitmap |  95.5 | 92.3 | 72.0 |  4.7 |  5.3 |       70.6 |       69.0 |
| mixed sizes     | 256 MiB    | list   |  95.5 | 95.5 | 95.5 | 95.6 | 95.6 |       95.6 |       95.5 |
| mixed sizes     | 256 MiB    | buddy  |  95.5 | 97.7 | 90.5 | 12.5 |  0.0 |       97.4 |       89.5 |
| mixed sizes     | holes      | bitmap |  41.3 | 39.4 | 24.0 |  0.0 |  0.0 |       24.1 |       25.1 |
| mixed sizes     | holes      | list   |  41.3 | 41.3 | 41.3 | 41.3 | 41.3 |       41.3 |       41.3 |
| mixed sizes     | holes      | buddy  |  41.3 | 37.4 | 17.0 |  0.0 |  0.0 |       12.2 |        3.8 |
| mixed sizes     | 5 GiB, cut | bitmap |  99.7 | 98.3 | 85.8 |  0.0 |  1.6 |       87.6 |       88.0 |
| mixed sizes     | 5 GiB, cut | list   |  99.7 | 99.7 | 99.7 | 99.6 | 99.6 |       99.6 |       99.6 |
| mixed sizes     | 5 GiB, cut | buddy  |  99.7 | 99.6 | 98.0 | 16.5 | 17.4 |       82.8 |       92.8 |
| short lifetimes | 256 MiB    | bitmap |  95.5 | 95.3 | 92.4 | 61.4 | 47.4 |       52.7 |       53.1 |
| short lifetimes | 256 MiB    | list   |  95.5 | 95.3 | 92.4 | 61.4 | 47.4 |       51.1 |       51.5 |
| short lifetimes | 256 MiB    | buddy  |  95.5 | 99.8 | 98.8 | 92.1 | 47.5 |       59.1 |       59.5 |
| short lifetimes | holes      | bitmap |  41.3 | 41.0 | 44.6 | 23.0 |  0.0 |       31.9 |       32.2 |
| short lifetimes | holes      | list   |  41.3 | 41.0 | 44.6 | 23.0 |  0.0 |       31.9 |       32.2 |
| short lifetimes | holes      | buddy  |  41.3 | 45.4 | 81.3 | 92.1 | 47.5 |       47.9 |       48.3 |
| short lifetimes | 5 GiB, cut | bitmap |  99.7 | 99.7 | 99.4 | 99.3 | 95.2 |       63.4 |       63.2 |
| short lifetimes | 5 GiB, cut | list   |  99.7 | 99.7 | 99.2 | 99.3 | 95.2 |       63.2 |       62.9 |
| short lifetimes | 5 GiB, cut | buddy  |  99.7 | 99.9 | 99.8 | 99.3 | 95.4 |       64.1 |       63.9 |

## Refused requests for pages (pages in use after them), rows without any left out

| run         | map        | method |                10 % |                 50 % |                 90 % |                 99 % |           50 % again |
|-------------|------------|--------|--------------------:|---------------------:|---------------------:|---------------------:|---------------------:|
| mixed sizes | 256 MiB    | bitmap |   0 of 10069 (10 %) |    0 of 10327 (49 %) |  171 of 10413 (83 %) |  382 of 10284 (85 %) |    0 of 10139 (50 %) |
| mixed sizes | 256 MiB    | list   | 9117 of 10069 (0 %) |  9335 of 10327 (0 %) |  9384 of 10413 (0 %) |  9265 of 10284 (0 %) |  9106 of 10139 (0 %) |
| mixed sizes | 256 MiB    | buddy  |   0 of 10069 (11 %) |    0 of 10327 (58 %) |  398 of 10413 (94 %) |  581 of 10284 (95 %) |    0 of 10139 (60 %) |
| mixed sizes | holes      | bitmap |   0 of 10069 (10 %) |    0 of 10327 (49 %) |  505 of 10413 (71 %) |  666 of 10284 (75 %) |    0 of 10139 (50 %) |
| mixed sizes | holes      | list   | 9117 of 10069 (0 %) |  9335 of 10327 (0 %) |  9384 of 10413 (0 %) |  9265 of 10284 (0 %) |  9106 of 10139 (0 %) |
| mixed sizes | holes      | buddy  |   0 of 10069 (11 %) |   29 of 10327 (57 %) |  948 of 10413 (76 %) | 1046 of 10284 (80 %) |   35 of 10139 (60 %) |
| mixed sizes | 5 GiB, cut | bitmap |   0 of 10695 (10 %) |    0 of 13041 (50 %) |   20 of 13985 (89 %) |  336 of 12800 (89 %) |    0 of 11179 (50 %) |
| mixed sizes | 5 GiB, cut | list   | 9676 of 10695 (0 %) | 11760 of 13041 (0 %) | 12603 of 13985 (0 %) | 11536 of 12800 (0 %) | 10001 of 11179 (0 %) |
| mixed sizes | 5 GiB, cut | buddy  |   0 of 10695 (12 %) |    0 of 13041 (60 %) |  574 of 13985 (99 %) |  899 of 12800 (99 %) |    0 of 11179 (60 %) |

## Pages lost to rounding, of the pages in use, rows without any left out

| run         | map        | method |           10 % |            50 % |             90 % |             99 % |      50 % again |
|-------------|------------|--------|---------------:|----------------:|-----------------:|-----------------:|----------------:|
| mixed sizes | 256 MiB    | buddy  |   1086 of 7190 |   5390 of 36664 |   10054 of 59154 |   10656 of 60356 |   6697 of 38025 |
| mixed sizes | holes      | buddy  |   1086 of 7190 |   5209 of 36152 |    8867 of 47890 |    9614 of 50372 |   6697 of 38025 |
| mixed sizes | 5 GiB, cut | buddy  | 10590 of 68608 | 58604 of 352511 | 100903 of 583586 | 105170 of 583894 | 57549 of 350981 |

## Average time per request in ns: from single times / from all requests together

| run             | map        | method |      10 % |        50 % |        90 % |        99 % |  50 % again |
|-----------------|------------|--------|----------:|------------:|------------:|------------:|------------:|
| single pages    | 256 MiB    | bitmap |   26 / 24 |     31 / 30 |     36 / 35 |     38 / 36 |     29 / 28 |
| single pages    | 256 MiB    | list   |   22 / 17 |     25 / 35 |     26 / 37 |     27 / 38 |     27 / 36 |
| single pages    | 256 MiB    | buddy  |   33 / 51 |     41 / 72 |     46 / 66 |     48 / 84 |     76 / 92 |
| single pages    | holes      | bitmap |   31 / 29 |     37 / 34 |     42 / 39 |     45 / 41 |     36 / 32 |
| single pages    | holes      | list   |   29 / 30 |     32 / 41 |     34 / 46 |     33 / 52 |     34 / 47 |
| single pages    | holes      | buddy  |   41 / 40 |     44 / 62 |     44 / 65 |     46 / 66 |     74 / 85 |
| single pages    | 5 GiB, cut | bitmap |   34 / 32 |     91 / 80 |   144 / 135 |   147 / 142 |     71 / 62 |
| single pages    | 5 GiB, cut | list   |   23 / 33 |     38 / 45 |     68 / 64 |     70 / 63 |     67 / 62 |
| single pages    | 5 GiB, cut | buddy  |   36 / 58 |     53 / 71 |     77 / 99 |    81 / 105 |   151 / 166 |
| mixed sizes     | 256 MiB    | bitmap | 130 / 137 |   356 / 357 |   546 / 562 |   612 / 616 |   364 / 378 |
| mixed sizes     | 256 MiB    | list   |   21 / 18 |     21 / 20 |     20 / 22 |     21 / 21 |     21 / 18 |
| mixed sizes     | 256 MiB    | buddy  |   50 / 48 |     52 / 48 |     50 / 46 |     50 / 45 |     52 / 49 |
| mixed sizes     | holes      | bitmap | 201 / 216 |   716 / 763 | 1174 / 1237 | 1282 / 1393 |   722 / 744 |
| mixed sizes     | holes      | list   |   26 / 26 |     27 / 26 |     27 / 26 |     27 / 26 |     27 / 26 |
| mixed sizes     | holes      | buddy  |   55 / 53 |     56 / 53 |     51 / 48 |     51 / 47 |     56 / 53 |
| mixed sizes     | 5 GiB, cut | bitmap | 489 / 501 | 1721 / 1895 | 3158 / 3372 | 3719 / 3993 | 1940 / 1974 |
| mixed sizes     | 5 GiB, cut | list   |   18 / 20 |     19 / 17 |     18 / 18 |     18 / 17 |     18 / 17 |
| mixed sizes     | 5 GiB, cut | buddy  |   53 / 51 |     62 / 52 |     70 / 61 |     68 / 60 |     70 / 59 |
| short lifetimes | 256 MiB    | bitmap |   24 / 21 |     24 / 21 |     24 / 21 |     24 / 22 |     24 / 21 |
| short lifetimes | 256 MiB    | list   |   21 / 18 |     21 / 17 |     22 / 19 |     22 / 17 |     21 / 18 |
| short lifetimes | 256 MiB    | buddy  |   31 / 31 |     31 / 32 |     30 / 31 |     31 / 30 |     31 / 30 |
| short lifetimes | holes      | bitmap |   30 / 28 |     30 / 27 |     30 / 28 |     31 / 28 |     30 / 28 |
| short lifetimes | holes      | list   |   30 / 31 |     31 / 31 |     35 / 30 |     34 / 32 |     31 / 29 |
| short lifetimes | holes      | buddy  |   38 / 36 |     37 / 36 |     38 / 37 |     37 / 36 |     38 / 37 |
| short lifetimes | 5 GiB, cut | bitmap |   22 / 19 |     22 / 20 |     23 / 20 |     23 / 20 |     22 / 20 |
| short lifetimes | 5 GiB, cut | list   |   18 / 16 |     18 / 16 |     18 / 15 |     18 / 16 |     18 / 15 |
| short lifetimes | 5 GiB, cut | buddy  |   30 / 28 |     30 / 30 |     30 / 28 |     30 / 28 |     32 / 28 |

## Two measurements apart, in ns: medians / slowest 1 %

| run             | map        | method |         10 % |         50 % |         90 % |         99 % |   50 % again |
|-----------------|------------|--------|-------------:|-------------:|-------------:|-------------:|-------------:|
| single pages    | 256 MiB    | bitmap |    0.1 / 2.0 |    0.0 / 8.0 |   0.0 / 12.0 |   0.1 / 12.0 |    0.0 / 4.0 |
| single pages    | 256 MiB    | list   |    1.7 / 9.7 |   1.9 / 37.9 |   0.2 / 50.0 |   1.8 / 55.9 |   1.8 / 66.0 |
| single pages    | 256 MiB    | buddy  |   2.0 / 46.0 |   5.7 / 69.8 |  11.5 / 85.6 |   9.7 / 73.9 |  9.6 / 115.8 |
| single pages    | holes      | bitmap |    0.0 / 2.0 |   0.1 / 10.0 |    0.1 / 1.9 |   0.0 / 10.0 |   1.8 / 19.9 |
| single pages    | holes      | list   |   1.9 / 18.0 |    0.1 / 6.1 |   0.0 / 42.0 |    5.9 / 5.8 |   4.0 / 10.0 |
| single pages    | holes      | buddy  |   6.0 / 11.9 |   2.0 / 14.0 |   4.0 / 30.0 |   4.0 / 18.0 |   6.0 / 22.0 |
| single pages    | 5 GiB, cut | bitmap |   0.1 / 10.1 |   0.1 / 64.1 |  0.2 / 117.0 |   0.2 / 30.3 |   0.2 / 16.2 |
| single pages    | 5 GiB, cut | list   |    0.3 / 7.7 |   3.9 / 21.9 |   3.8 / 15.8 |  11.5 / 31.5 |  13.7 / 13.7 |
| single pages    | 5 GiB, cut | buddy  |   1.9 / 64.0 |  10.1 / 12.1 |  19.7 / 17.6 |   7.8 / 35.9 |   9.9 / 90.0 |
| mixed sizes     | 256 MiB    | bitmap |    0.1 / 6.1 |  10.1 / 54.1 | 12.0 / 114.2 | 18.1 / 122.3 | 15.9 / 112.1 |
| mixed sizes     | 256 MiB    | list   |    0.0 / 2.0 |    1.7 / 1.7 |   0.2 / 15.8 |    1.8 / 3.8 |   3.5 / 19.5 |
| mixed sizes     | 256 MiB    | buddy  |    1.7 / 9.7 |   1.8 / 19.8 |    1.8 / 1.8 |   0.1 / 30.2 |    0.2 / 3.8 |
| mixed sizes     | holes      | bitmap |   5.8 / 45.8 | 27.7 / 193.0 | 43.8 / 464.6 | 41.8 / 232.8 | 23.7 / 289.2 |
| mixed sizes     | holes      | list   |    2.0 / 9.9 |   2.1 / 18.1 |   0.1 / 10.0 |   2.0 / 16.0 |   2.1 / 25.9 |
| mixed sizes     | holes      | buddy  |    0.1 / 6.1 |    0.1 / 8.1 |    0.1 / 6.2 |    1.8 / 3.8 |    3.8 / 5.8 |
| mixed sizes     | 5 GiB, cut | bitmap | 21.9 / 154.1 | 53.9 / 100.0 | 89.3 / 337.7 | 44.4 / 387.2 |  43.5 / 56.0 |
| mixed sizes     | 5 GiB, cut | list   |    1.9 / 3.9 |   1.9 / 11.9 |    0.1 / 0.1 |    0.2 / 1.9 |    0.1 / 2.0 |
| mixed sizes     | 5 GiB, cut | buddy  |    2.0 / 8.0 |    0.1 / 4.0 |    3.9 / 9.9 |   4.0 / 38.0 |   4.0 / 74.1 |
| short lifetimes | 256 MiB    | bitmap |    0.1 / 0.1 |    0.0 / 2.0 |    0.0 / 0.0 |    0.0 / 2.0 |    0.1 / 0.1 |
| short lifetimes | 256 MiB    | list   |   1.8 / 13.7 |    1.8 / 1.8 |    1.9 / 6.0 |    1.8 / 5.8 |    2.0 / 4.0 |
| short lifetimes | 256 MiB    | buddy  |    0.1 / 1.9 |    0.1 / 1.9 |    0.0 / 2.0 |    0.0 / 4.0 |    0.1 / 4.0 |
| short lifetimes | holes      | bitmap |    1.8 / 0.2 |    1.8 / 2.3 |    0.0 / 2.0 |    0.1 / 0.1 |    2.0 / 0.1 |
| short lifetimes | holes      | list   |   1.9 / 10.1 |    0.0 / 8.0 |   1.9 / 22.1 |   1.9 / 12.0 |    0.1 / 5.9 |
| short lifetimes | holes      | buddy  |   1.9 / 10.0 |    2.1 / 6.1 |    0.1 / 4.0 |    1.9 / 3.9 |    2.0 / 4.0 |
| short lifetimes | 5 GiB, cut | bitmap |    0.1 / 0.1 |    0.0 / 0.0 |    0.1 / 1.9 |    0.1 / 0.1 |    0.0 / 0.0 |
| short lifetimes | 5 GiB, cut | list   |    2.0 / 1.9 |    0.1 / 3.9 |    0.1 / 1.9 |    0.0 / 8.0 |    0.0 / 2.0 |
| short lifetimes | 5 GiB, cut | buddy  |    2.0 / 2.1 |    1.9 / 9.9 |    2.0 / 6.0 |   0.1 / 11.9 |   1.8 / 37.9 |
