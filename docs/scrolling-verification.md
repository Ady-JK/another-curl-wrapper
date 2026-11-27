# Native scrolling verification

Local macOS verification, November 27, 2026. Rust + GPUI remain unchanged as the application stack. No dependencies, registries, toolchains or remote branches were changed.

## Follow-up: ordinary scroll invalidation

The scene-only checks below did not establish ordinary scroll smoothness. A subsequent native wheel probe reproduced the remaining slowdown in Recent runs and Flow details: both wheel handlers invalidated the `AcwApp` view, rebuilding unrelated workbench regions on each event.

The sidebar, request pane, response pane and selected Flow inspector now have separate cached GPUI view boundaries. Wheel events invalidate their owning region; explicit model notifications invalidate all regions. Existing actions and focus remain attached to the application. The approved layout is unchanged.

Successful local observations with normal display scheduling, development tools enabled, motion enabled, 120 Hz fractional wheel input and the oversized scrolling fixture (milliseconds between display callbacks):

| Region | Before p50 | After p50 | Before p95 | After p95 |
| --- | ---: | ---: | ---: | ---: |
| Recent runs | 40.92 | 8.86 | 43.41 | 10.03 |
| Flow details | 40.94 | 10.43 | 43.61 | 11.80 |

These observations used no forced refreshes or draws during the measured interval. Actual root render passes rose from 49 to 217 for Recent runs and from 50 to 188 for Flow details over roughly two seconds. Offsets sampled after native frames changed throughout both gestures. These are display-scheduler observations, **not GPU presentation measurements or physical trackpad verification**.

The [follow-up evidence](scroll-invalidation-evidence.json) preserves those successful samples separately from cache-invalidation tests and the repeated full scroll matrix. Timing attempts while the native window was inactive delivered no redraws and were rejected. After the owner unlocked the Mac, both baseline and fixed-build runs passed with an active window and no fallback draws. The interactive cadence command requires an awake, unlocked desktop with the test window visible.

```sh
# Routing, focus, edge coverage, and cache isolation; offline disposable fixtures.
make test-native-scroll
# Normal display scheduling; explicitly fails if the window does not render.
make test-native-scroll-cadence
# Compare the previous implementation without switching the checked-out branch.
python3 scripts/test-native-scroll-dispatch.py --group sustained --dev-lab --baseline-ref 6b61279 --output target/scroll-before.json
```

The cache-isolation mode uses explicit draws without `Window::refresh()`, so GPUI can retain clean sibling views even on an inactive desktop. Its redraw counts verify that scrolling does not rebuild the request editor or opposite pane. A separate model-notification check verifies that every mounted region refreshes. Manual-draw results are labeled and excluded from cadence claims.

## Earlier virtualization work

- Request trees, open tabs, editable parameter/header tables, recent runs, response headers, certificate chains, Capture, projects and environment lists render their visible rows. Editable rows retain their native focus scope when scrolled out of view; adding a row reveals it.
- cURL and Capture presentations are cached in memory instead of being reconstructed on every wheel event. Capture reveal/masking, clearing and replacement invalidate the cache.
- Text editors share a line index until their contents change. Scrolling no longer scans the entire input or shapes a distant cursor line. Horizontal offsets stay stable when shorter lines come into view.
- Single-line fields pass predominantly vertical gestures, including small horizontal trackpad jitter, to the enclosing panel. Flow URLs and their inspector keep horizontal and vertical axes separate.
- Variable-height lists measure their extents when content, font or width changes. This works around GPUI 0.2.2 clamping wheel movement to previously measured rows. List rows have explicit widths, and editor typography/padding is supplied by their containing views.
- Tab viewport selection clamps overscroll before deciding which tabs to mount, preventing blank areas after fast flicks.
- The approved [short-pane Flow design](mockups/flow-short-pane.svg) uses the available Flow area for the selected hop when a split inspector would be clipped. Close returns to the hop list without changing saved pane preferences. Larger Flow areas retain the resizable inspector.

## Reproduce

```sh
make fmt-check
make check
make test
make test-core
make test-native
make test-native-scroll
make test-large-json
make build
```

`make test-native-scroll` runs offline. It uses disposable synthetic projects and produces metadata in `target/scroll-audit*.json`. It does not open the user's saved projects or send requests. The separate large-JSON checks use generated loopback responses; payloads are not written to disk.

The scroll audit covers request Params, Headers, all auth kinds, Body, cURL and Options; response Body, Headers, Timeline, TLS, Connection and Flow; both Capture messages and its list; collection overview; all four app-settings sections; environment editing/selection; font selection; project and collection auth settings; command palette; move/import dialogs; projects; recent runs; open-tab and editor-tab strips; and resizing/reopening the Flow inspector.

The matrix uses 1400×900, 960×720 and the minimum 900×600 window sizes. Profiles are graphite dark at default font sizes, and light with interface size 18/editor size 22. Fixtures include 120 additional open requests, 120 editable rows of each kind, a 3,000-line request body, 50 runs, 180 response headers, 16 certificates, 300 captures, 80 project/environment entries, 40 environment variables and 64 Flow steps.

Regular region scenarios check fractional movement, both scroll edges and the final item. Additional assertions check editor focus retention, reveal after adding a row, vertical diagonal gestures over long fields, horizontal Flow URLs, returning from the inspector, font inheritance and tab coverage after overscroll. Panels that fit their viewport are checked for bounded, unchanged offsets.

## Evidence

The machine-readable [measurement record](scrolling-evidence.json) contains the scenario results, before/after scene timings, source fingerprints and large-response observations. All data in that file is synthetic metadata.

- **294 scenario runs passed:** 49 scenarios × 3 window sizes × 2 appearance profiles; 876 wheel observations. No unexpected region moved. Expected parent scrolling for diagonal gestures over single-line fields is recorded separately.
- **395 workspace tests** and **382 headless tests** passed, plus all seven existing native controller/restart workflows.
- Four optimized large-response tests and all four native **255 MiB** payload shapes passed: records, a giant string, tiny tokens and gzip. Each reached its final continuous row and passed cancellation/body-limit checks. Key/string/number/literal/punctuation syntax roles were checked in both themes.
- The optimized native bundle passed metadata and signature verification with `debug=false` and `development_tools=false`.

Representative warmed scene-construction measurements, wide/default-font fixture (milliseconds):

| Panel | Before p50 | After p50 | After p95 |
| --- | ---: | ---: | ---: |
| Params | 139.2 | 19.9 | 20.3 |
| cURL preview | 551.0 | 15.7 | 15.8 |
| Response headers | 267.2 | 15.1 | 15.5 |
| TLS certificates | 165.6 | 15.2 | 15.2 |
| Capture list | 150.6 | 12.6 | 12.7 |
| Capture message | 146.0 | 12.4 | 13.2 |
| Projects | 29.7 | 3.2 | 3.6 |

For the 255 MiB cases, at most 28 response rows were built in a frame. The raw/light/22-point case had scene CPU p95 **13.328 ms**. Peak child-process RSS across the native payload checks was **690.2 MiB**; this is not a system/GPU memory total.


## What the measurements mean

The audit launches the actual native app and dispatches wheel events through GPUI's window event router. GPUI 0.2.2 exposes that method with a private result type, so the runner copies the cached crate and app sources into a temporary directory, makes only that type public, and builds offline. Framework runtime behavior is unchanged. The repository manifest, lockfile, dependency source and registry configuration are untouched; the ordinary debug binary is rebuilt afterward.

Timing samples cover native CPU scene construction, not GPU presentation or hardware FPS. The earlier baseline uses scroll controllers with the same synthetic corpus; final routing checks use native in-process wheel events. Warm scrolling is measured separately from initial layout, font changes and list remeasurement. These are local observations, not universal frame-rate guarantees.

Physical trackpad delivery, GPU presentation, real mouse dragging and Windows/Linux were not validated. The follow-up above adds native display-callback observations; the older measurements in this section remain scene-construction checks. Window-only screen capture was attempted but unavailable; visual-layout evidence comes from rendered bounds and event hit testing. No Accessibility or screen-recording permissions were changed.
