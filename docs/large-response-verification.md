# Large response verification

Local macOS arm64 verification on November 27, 2026. Payloads are synthetic,
generated in memory one at a time, and never committed, exported or copied to
the clipboard. All HTTP traffic uses loopback. Existing dependencies and package
configuration are unchanged. These are explicit development tests, not a load
testing feature in the app.

## Reproduce

```sh
make test-large-json
```

This runs optimized library checks and the existing debug-native scripting path.
For a smaller native check after building the workspace:

```sh
python3 scripts/test-native-large-json.py --size-mib 16 --shape records
```

The full run uses exactly **267,386,880 bytes (255 MiB)** per body. Native cases
cover repeated JSON records, a single huge string, a tiny-value array, and a gzip
response decoding to that size. The model suite also covers a malformed JSON tail.

Checks include shared payload ownership, bounded index size, source-preserving
formatting, all syntax roles, raw/pretty changes, first/middle/last-row access,
continuous scrolling, end-of-body search, horizontal scrolling, light/dark mode,
22 px text, cancellation and a clear failure above the 256 MiB received limit.
The ordinary transport suite separately checks decoded and stacked-encoding limits.

## Optimized document model

Prepared off the UI thread, without a JSON object tree or full formatted copy.
Seek measurements request up to 40 display rows at eleven positions across each
document; they are model CPU work, not whole-frame or display measurements.

| 255 MiB input | Display rows | Index allocation | Prepare | Worst sampled seek |
| --- | ---: | ---: | ---: | ---: |
| Records, Pretty | 38,198,122 | 24 MiB | 1,039.9 ms | 0.013 ms |
| Records, Raw | 261,120 | 96 KiB | 988.8 ms | 0.300 ms |
| One string | 261,120 | 96.1 KiB | 187.2 ms | 0.009 ms |
| Tiny values | 133,693,441 | 48 MiB | 1,978.4 ms | 0.008 ms |
| Malformed JSON | 261,120 | 96 KiB | 260.8 ms | 0.058 ms |

The index allocation excludes the source buffer, bounded row cache, transient
text/spans, HTTP buffers and UI state. Original and decoded buffers are distinct.
The 256 MiB request cap and 64 MiB history budget are not RSS limits.

## Native scene measurements and limits

The native script constructs real GPUI scenes and samples 180 scrolling frames
per case. It keeps pixel coordinates in an 8,192-row moving window and prepares
only visible rows, with a three-block cache capped at 128 rows per block. The
whole-document scrollbar and wheel navigation remain continuous, without pages.

macOS occlusion suppresses ordinary display callbacks in this environment, so the
script explicitly draws scenes. These measurements use an **unoptimized debug
binary** and do not include GPU presentation. The script's callback cadence also
includes an explicit 8 ms test timer; it must not be converted into display FPS.
Both elapsed scene time and thread CPU time are reported.

Recorded serial run, in milliseconds (elapsed scene construction):

| Native 255 MiB case | Row build p95 | Scene p50 | Scene p95 |
| --- | ---: | ---: | ---: |
| Records, Pretty | 0.125 | 13.758 | 14.494 |
| Records, Raw | 0.757 | 16.418 | 17.257 |
| Raw, light theme, 22 px, horizontal scroll | 3.048 | 62.690 | 95.012 |
| One string | 0.382 | 15.231 | 16.080 |
| Tiny values | 0.117 | 13.807 | 14.530 |
| gzip, Pretty | 0.115 | 14.373 | 14.907 |

At most 28 rows were materialized for a visible range in this run. Peak child
process RSS was 650.9 MiB, including the over-limit scenarios. The enlarged-font
debug case remains expensive (thread CPU p95 86.360 ms), despite bounded row work.
It needs profiling in an active packaged app before claiming high-refresh-rate
scrolling at every font size. Ordinary-size raw scene construction improved from
an earlier 109/133 ms median/p95 observation to 16.4/17.3 ms after width constraints,
horizontal shaping bounds and row caching. All figures are local observations,
not portable performance guarantees.

Physical trackpad/wheel gestures, actual refresh-rate FPS, native focus events,
pixel appearance and perceived drawer fluidity still need hands-on validation.
Windows/Linux execution remains unverified because only this Mac is available.
No maximum-FPS guarantee is made from these controller/model checks.

Final gates passed: formatting, both desktop/development checks, 387 ordinary
Rust tests, 376 headless tests, all seven native controller/restart workflows,
all four explicit optimized large-payload tests and all four native payload
workflows. The four expensive tests are ignored by the ordinary suite and run
explicitly by `make test-large-json`. The packaged macOS release passed metadata,
signature and release-flavor verification with development tools disabled.

A further 255 MiB records regression checks cancellation while preparation and a
new network request overlap, restoration of the displayed Raw/Pretty mode, and
retrying the canceled mode. Required checks and release verification passed after
that fix. In this rerun, the enlarged-font debug scene p95 was 106.143 ms elapsed
and 86.383 ms thread CPU, reinforcing the high-refresh-rate validation limitation.

The drawer's pure spring tests cover monotonic settling and position/velocity
continuity on reversal. Native controller checks cover intermediate/final geometry,
reversal, reduced motion, layout restoration and Recent runs persistence. The
production animation uses GPUI's display-frame driver rather than a 16 ms timer.
