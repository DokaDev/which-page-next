# Measurements

Output of `make measure` at commit 5087f18 on 2026-12-26. How it is measured: [plan.md](plan.md#measurements).

- "5 GiB, cut" is the map of a machine with 5 GiB, cut to its lowest 2.25 GiB of usable memory.
- "50 % again" comes after 99 %. "50 % later" is the same after every page in use was replaced about 8 more times.
- The list serves single pages only. In the run with mixed sizes nearly all of its requests are refused and memory stays almost empty, so its times and shares there say nothing next to the others.

## Start

| map        | method | first page after | measured again | bookkeeping |      per GiB |
|------------|--------|-----------------:|---------------:|------------:|-------------:|
| 256 MiB    | bitmap |           1.6 µs |         1.5 µs |     3 pages |  50921 bytes |
| 256 MiB    | list   |         832.8 µs |       813.0 µs |     3 pages |  50921 bytes |
| 256 MiB    | buddy  |           3.0 µs |         3.0 µs |     5 pages |  84869 bytes |
| holes      | bitmap |           3.4 µs |         3.4 µs |     4 pages |  67895 bytes |
| holes      | list   |         814.1 µs |       857.7 µs |     4 pages |  67895 bytes |
| holes      | buddy  |          18.7 µs |        18.6 µs |     6 pages | 101842 bytes |
| 5 GiB, cut | bitmap |          11.7 µs |        11.4 µs |    19 pages |  34588 bytes |
| 5 GiB, cut | list   |        7841.1 µs |      7879.2 µs |    19 pages |  34588 bytes |
| 5 GiB, cut | buddy  |          31.0 µs |        34.3 µs |    37 pages |  67356 bytes |

## Time per request in ns, single pages: median / 1 % take longer than

| request | map        | method |     10 % |     50 % |      90 % |      99 % | 50 % again |
|---------|------------|--------|---------:|---------:|----------:|----------:|-----------:|
| alloc   | 256 MiB    | bitmap |  31 / 48 | 35 / 123 |  37 / 206 |  39 / 226 |   31 / 106 |
| alloc   | 256 MiB    | list   |  19 / 31 |  19 / 29 |   19 / 29 |   19 / 39 |    19 / 30 |
| alloc   | 256 MiB    | buddy  |  31 / 40 |  31 / 47 |   31 / 49 |   31 / 61 |   31 / 204 |
| alloc   | holes      | bitmap |  37 / 54 | 41 / 126 |  43 / 215 |  43 / 232 |   37 / 110 |
| alloc   | holes      | list   |  23 / 32 |  23 / 32 |   23 / 33 |   23 / 43 |    23 / 36 |
| alloc   | holes      | buddy  |  35 / 50 |  36 / 54 |   36 / 52 |   36 / 62 |   37 / 184 |
| alloc   | 5 GiB, cut | bitmap | 35 / 198 | 60 / 928 | 89 / 1575 | 91 / 1630 |   29 / 685 |
| alloc   | 5 GiB, cut | list   |  17 / 48 |  17 / 54 |  17 / 113 |  17 / 121 |    17 / 76 |
| alloc   | 5 GiB, cut | buddy  |  29 / 39 |  29 / 39 |   29 / 53 |  29 / 120 |   29 / 339 |
| free    | 256 MiB    | bitmap |  21 / 23 |  21 / 24 |   20 / 23 |   21 / 23 |    20 / 23 |
| free    | 256 MiB    | list   |  25 / 41 |  32 / 70 |   33 / 88 |  31 / 101 |    31 / 76 |
| free    | 256 MiB    | buddy  |  34 / 56 |  39 / 82 |  42 / 126 |  41 / 128 |   42 / 612 |
| free    | holes      | bitmap |  25 / 31 |  25 / 33 |   25 / 35 |   25 / 34 |    25 / 33 |
| free    | holes      | list   |  29 / 44 |  34 / 55 |   36 / 69 |   35 / 72 |    35 / 60 |
| free    | holes      | buddy  |  43 / 72 |  50 / 77 |  50 / 103 |  50 / 103 |   52 / 624 |
| free    | 5 GiB, cut | bitmap |  19 / 23 |  19 / 23 |   19 / 25 |   19 / 25 |    19 / 29 |
| free    | 5 GiB, cut | list   |  30 / 74 | 37 / 198 |  94 / 302 |  91 / 287 |  100 / 303 |
| free    | 5 GiB, cut | buddy  |  41 / 76 | 58 / 215 | 110 / 319 | 116 / 326 |  126 / 990 |

## Time per request in ns, mixed sizes: median / 1 % take longer than

| request | map        | method |       10 % |         50 % |         90 % |         99 % |   50 % again |
|---------|------------|--------|-----------:|-------------:|-------------:|-------------:|-------------:|
| alloc   | 256 MiB    | bitmap |  191 / 682 |   594 / 1926 |   923 / 2997 |  1022 / 3228 |   602 / 1952 |
| alloc   | 256 MiB    | list   |    19 / 21 |      19 / 21 |      19 / 21 |      19 / 21 |      19 / 21 |
| alloc   | 256 MiB    | buddy  |    43 / 75 |      45 / 97 |      41 / 84 |      41 / 76 |      45 / 90 |
| alloc   | holes      | bitmap | 257 / 1527 |   820 / 6116 |  1276 / 8295 |  1461 / 8479 |   846 / 6218 |
| alloc   | holes      | list   |    23 / 28 |      23 / 27 |      23 / 29 |      23 / 27 |      23 / 28 |
| alloc   | holes      | buddy  |    54 / 93 |     52 / 108 |     46 / 108 |      46 / 89 |      53 / 92 |
| alloc   | 5 GiB, cut | bitmap | 808 / 2589 | 2583 / 10648 | 5038 / 18811 | 5958 / 20274 | 3251 / 10373 |
| alloc   | 5 GiB, cut | list   |    17 / 21 |      17 / 29 |      17 / 21 |      17 / 32 |      17 / 21 |
| alloc   | 5 GiB, cut | buddy  |   43 / 109 |      46 / 99 |     44 / 148 |     42 / 157 |     46 / 102 |
| free    | 256 MiB    | bitmap |    27 / 51 |      27 / 53 |      27 / 54 |      27 / 54 |      27 / 53 |
| free    | 256 MiB    | list   |    20 / 21 |      20 / 22 |      20 / 21 |      19 / 21 |      20 / 21 |
| free    | 256 MiB    | buddy  |   48 / 123 |     51 / 128 |     51 / 125 |     51 / 119 |     51 / 134 |
| free    | holes      | bitmap |    31 / 56 |      31 / 59 |      31 / 60 |      31 / 58 |      31 / 58 |
| free    | holes      | list   |    25 / 31 |      25 / 31 |      26 / 31 |      25 / 31 |      26 / 32 |
| free    | holes      | buddy  |    56 / 93 |     58 / 101 |      56 / 97 |      56 / 99 |      58 / 99 |
| free    | 5 GiB, cut | bitmap |    25 / 49 |      25 / 51 |      25 / 53 |      25 / 53 |     25 / 105 |
| free    | 5 GiB, cut | list   |    17 / 21 |      17 / 21 |      17 / 21 |      17 / 21 |      17 / 21 |
| free    | 5 GiB, cut | buddy  |   51 / 123 |     60 / 147 |     66 / 226 |     66 / 244 |     64 / 284 |

## Time per request in ns, short lifetimes: median / 1 % take longer than

| request | map        | method |     10 % |     50 % |     90 % |     99 % | 50 % again |
|---------|------------|--------|---------:|---------:|---------:|---------:|-----------:|
| alloc   | 256 MiB    | bitmap |  27 / 41 |  27 / 41 |  27 / 41 |  27 / 42 |    27 / 41 |
| alloc   | 256 MiB    | list   |  19 / 24 |  19 / 22 |  19 / 28 |  19 / 94 |    19 / 22 |
| alloc   | 256 MiB    | buddy  |  31 / 38 |  31 / 39 |  31 / 38 |  31 / 37 |    31 / 39 |
| alloc   | holes      | bitmap |  33 / 47 |  33 / 47 |  34 / 50 |  35 / 51 |    33 / 49 |
| alloc   | holes      | list   |  23 / 31 |  23 / 29 |  23 / 36 |  23 / 97 |    23 / 29 |
| alloc   | holes      | buddy  |  37 / 48 |  37 / 48 |  35 / 47 |  37 / 45 |    37 / 48 |
| alloc   | 5 GiB, cut | bitmap |  25 / 39 |  26 / 42 |  27 / 43 |  27 / 43 |    26 / 41 |
| alloc   | 5 GiB, cut | list   |  17 / 22 |  17 / 22 |  17 / 21 |  17 / 22 |    17 / 21 |
| alloc   | 5 GiB, cut | buddy  |  29 / 37 |  29 / 42 |  29 / 37 |  29 / 37 |    29 / 37 |
| free    | 256 MiB    | bitmap |  21 / 23 |  21 / 23 |  21 / 23 |  20 / 23 |    20 / 23 |
| free    | 256 MiB    | list   |  21 / 26 |  21 / 26 |  21 / 29 |  21 / 24 |    21 / 31 |
| free    | 256 MiB    | buddy  |  31 / 86 |  31 / 84 |  31 / 82 |  29 / 83 |    31 / 85 |
| free    | holes      | bitmap |  25 / 32 |  25 / 32 |  26 / 33 |  26 / 32 |    25 / 32 |
| free    | holes      | list   |  25 / 33 |  26 / 34 |  26 / 32 |  25 / 31 |    25 / 36 |
| free    | holes      | buddy  | 38 / 104 | 39 / 104 | 40 / 103 | 38 / 104 |   39 / 104 |
| free    | 5 GiB, cut | bitmap |  19 / 23 |  19 / 23 |  19 / 22 |  19 / 23 |    19 / 23 |
| free    | 5 GiB, cut | list   |  19 / 23 |  18 / 24 |  18 / 23 |  18 / 22 |    19 / 25 |
| free    | 5 GiB, cut | buddy  |  29 / 80 |  31 / 88 |  31 / 77 |  31 / 79 |    30 / 46 |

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
| single pages    | 256 MiB    | bitmap |   26 / 24 |     32 / 29 |     37 / 35 |     39 / 36 |     30 / 28 |
| single pages    | 256 MiB    | list   |   23 / 16 |     25 / 27 |     27 / 34 |     26 / 35 |     25 / 33 |
| single pages    | 256 MiB    | buddy  |   33 / 32 |     36 / 51 |     38 / 56 |     38 / 56 |     65 / 72 |
| single pages    | holes      | bitmap |   32 / 29 |     37 / 35 |     43 / 41 |     44 / 42 |     35 / 34 |
| single pages    | holes      | list   |   27 / 22 |     29 / 37 |     30 / 44 |     30 / 44 |     29 / 42 |
| single pages    | holes      | buddy  |   41 / 38 |     43 / 52 |     44 / 62 |     44 / 61 |     70 / 78 |
| single pages    | 5 GiB, cut | bitmap |   35 / 31 |     89 / 78 |   142 / 140 |   147 / 142 |     69 / 60 |
| single pages    | 5 GiB, cut | list   |   24 / 35 |     35 / 45 |     58 / 61 |     57 / 71 |     59 / 63 |
| single pages    | 5 GiB, cut | buddy  |   35 / 54 |     50 / 74 |     69 / 94 |     74 / 93 |   130 / 159 |
| mixed sizes     | 256 MiB    | bitmap | 131 / 133 |   356 / 360 |   547 / 557 |   610 / 613 |   362 / 366 |
| mixed sizes     | 256 MiB    | list   |   19 / 16 |     19 / 16 |     19 / 16 |     19 / 16 |     19 / 16 |
| mixed sizes     | 256 MiB    | buddy  |   49 / 48 |     51 / 49 |     49 / 47 |     48 / 46 |     51 / 50 |
| mixed sizes     | holes      | bitmap | 199 / 202 |   706 / 723 | 1152 / 1217 | 1268 / 1352 |   710 / 760 |
| mixed sizes     | holes      | list   |   24 / 21 |     24 / 21 |     25 / 21 |     24 / 21 |     25 / 21 |
| mixed sizes     | holes      | buddy  |   58 / 53 |     59 / 54 |     53 / 50 |     53 / 49 |     58 / 53 |
| mixed sizes     | 5 GiB, cut | bitmap | 479 / 477 | 1693 / 1713 | 3092 / 3152 | 3631 / 3732 | 1909 / 1939 |
| mixed sizes     | 5 GiB, cut | list   |   17 / 15 |     17 / 15 |     17 / 15 |     17 / 15 |     17 / 15 |
| mixed sizes     | 5 GiB, cut | buddy  |   51 / 49 |     56 / 50 |     61 / 52 |     61 / 51 |     63 / 52 |
| short lifetimes | 256 MiB    | bitmap |   24 / 22 |     24 / 22 |     24 / 22 |     24 / 23 |     24 / 22 |
| short lifetimes | 256 MiB    | list   |   20 / 16 |     20 / 16 |     20 / 17 |     20 / 18 |     20 / 17 |
| short lifetimes | 256 MiB    | buddy  |   32 / 30 |     32 / 30 |     31 / 29 |     31 / 30 |     32 / 30 |
| short lifetimes | holes      | bitmap |   30 / 28 |     30 / 29 |     30 / 29 |     31 / 28 |     30 / 28 |
| short lifetimes | holes      | list   |   25 / 21 |     25 / 22 |     25 / 22 |     25 / 22 |     25 / 23 |
| short lifetimes | holes      | buddy  |   38 / 36 |     39 / 36 |     38 / 36 |     38 / 36 |     39 / 36 |
| short lifetimes | 5 GiB, cut | bitmap |   23 / 20 |     23 / 20 |     24 / 20 |     24 / 20 |     23 / 20 |
| short lifetimes | 5 GiB, cut | list   |   17 / 15 |     18 / 15 |     17 / 15 |     18 / 15 |     18 / 15 |
| short lifetimes | 5 GiB, cut | buddy  |   29 / 29 |     31 / 28 |     30 / 27 |     30 / 28 |     30 / 27 |

## Two measurements apart, in ns: medians / slowest 1 %

| run             | map        | method |       10 % |        50 % |         90 % |        99 % |  50 % again |
|-----------------|------------|--------|-----------:|------------:|-------------:|------------:|------------:|
| single pages    | 256 MiB    | bitmap |  0.0 / 2.0 |   0.0 / 4.0 |    2.0 / 8.0 |   0.0 / 0.0 |   2.0 / 2.0 |
| single pages    | 256 MiB    | list   |  3.8 / 3.9 |  1.8 / 29.9 |   3.7 / 65.9 |  0.1 / 15.9 |  0.2 / 13.9 |
| single pages    | 256 MiB    | buddy  |  1.8 / 5.9 |   0.1 / 6.1 |   1.8 / 33.9 |  0.3 / 14.1 |   1.8 / 4.2 |
| single pages    | holes      | bitmap |  0.1 / 1.9 |   0.1 / 5.9 |   0.1 / 30.0 |  0.1 / 15.9 |   0.1 / 5.9 |
| single pages    | holes      | list   |  0.1 / 1.9 |   2.0 / 2.1 |   1.9 / 20.0 |  0.3 / 26.1 |   0.2 / 2.2 |
| single pages    | holes      | buddy  |  0.1 / 2.1 |  2.0 / 20.1 |   2.1 / 60.2 |  2.1 / 36.2 |  2.1 / 48.2 |
| single pages    | 5 GiB, cut | bitmap |  0.1 / 1.9 |  2.0 / 34.1 |   0.1 / 38.2 |  0.1 / 40.0 |  0.1 / 18.1 |
| single pages    | 5 GiB, cut | list   | 2.0 / 34.1 |  0.1 / 54.2 |  26.1 / 28.1 |  0.1 / 80.3 |  6.0 / 70.1 |
| single pages    | 5 GiB, cut | buddy  | 0.1 / 14.0 | 14.0 / 22.0 |  14.0 / 10.0 | 18.1 / 42.0 |   2.0 / 2.0 |
| mixed sizes     | 256 MiB    | bitmap |  0.1 / 0.1 |  8.0 / 34.0 |  12.0 / 51.1 | 25.9 / 30.6 |  0.1 / 15.0 |
| mixed sizes     | 256 MiB    | list   |  2.0 / 0.1 |   1.9 / 2.1 |    2.0 / 0.2 |   0.2 / 0.2 |   1.9 / 0.2 |
| mixed sizes     | 256 MiB    | buddy  |  1.9 / 3.9 |   0.2 / 3.9 |   0.2 / 10.2 |   0.1 / 3.9 |   0.2 / 9.9 |
| mixed sizes     | holes      | bitmap | 1.8 / 25.9 |  5.9 / 17.9 |  12.0 / 16.7 | 13.9 / 60.0 |  9.8 / 53.9 |
| mixed sizes     | holes      | list   |  0.1 / 2.1 |   0.1 / 0.1 |    1.9 / 0.1 |   0.1 / 0.1 |   2.2 / 2.2 |
| mixed sizes     | holes      | buddy  |  1.9 / 4.1 |   1.8 / 3.8 |    1.9 / 9.9 |   1.9 / 3.9 |   3.9 / 5.9 |
| mixed sizes     | 5 GiB, cut | bitmap |  1.9 / 2.1 | 34.1 / 18.5 | 34.0 / 119.2 | 8.0 / 304.7 | 11.9 / 52.0 |
| mixed sizes     | 5 GiB, cut | list   |  0.1 / 0.1 |  0.1 / 16.1 |    0.1 / 0.1 |   0.1 / 1.9 |   0.1 / 0.1 |
| mixed sizes     | 5 GiB, cut | buddy  | 0.1 / 11.9 |  5.7 / 39.8 |   5.8 / 76.0 |  5.9 / 52.0 |  5.8 / 55.9 |
| short lifetimes | 256 MiB    | bitmap |  0.0 / 0.0 |   0.1 / 0.1 |    0.1 / 0.1 |   1.8 / 1.9 |   1.9 / 0.1 |
| short lifetimes | 256 MiB    | list   |  0.1 / 6.0 |  0.1 / 10.0 |    0.0 / 8.0 |   0.1 / 6.1 |   0.0 / 4.0 |
| short lifetimes | 256 MiB    | buddy  |  0.0 / 2.0 |   0.1 / 2.0 |    0.1 / 2.0 |   0.1 / 0.1 |   0.0 / 4.0 |
| short lifetimes | holes      | bitmap |  0.1 / 1.9 |   0.0 / 2.0 |    1.8 / 3.8 |   1.9 / 1.9 |   0.0 / 2.0 |
| short lifetimes | holes      | list   |  0.1 / 0.1 |   1.9 / 1.9 |    2.1 / 6.1 |   0.1 / 4.1 |   0.0 / 2.0 |
| short lifetimes | holes      | buddy  |  1.9 / 5.9 |   0.0 / 2.0 |    2.0 / 0.0 |   2.0 / 2.0 |   0.0 / 2.0 |
| short lifetimes | 5 GiB, cut | bitmap |  0.0 / 4.0 |   1.9 / 4.0 |    0.0 / 2.0 |   0.0 / 0.0 |   1.9 / 0.1 |
| short lifetimes | 5 GiB, cut | list   |  0.1 / 2.1 |   2.0 / 2.0 |    2.1 / 0.1 |   2.1 / 2.1 |   0.1 / 4.0 |
| short lifetimes | 5 GiB, cut | buddy  |  0.1 / 2.0 |   0.1 / 9.9 |    0.1 / 0.1 |   0.1 / 0.1 |   1.9 / 9.9 |
