# Response handling

## Implemented

Response formatting and line preparation run on a worker. The displayed run is
swapped atomically when ready, so its headers/status and body always belong to
the same run. Superseded preparation tasks cannot replace a newer selection.
History navigation shares immutable runs instead of copying their bodies.

History retains up to 50 runs with a 64 MiB budget for retained request/response
body bytes. Oldest runs are evicted first. The newest run is always kept, even
when it alone exceeds the budget. This is a retention budget, not an RSS bound
or a download-size limit. Headers, allocator overhead, formatted text and active
background references are outside this body-byte accounting. Evicted runs no
longer retain per-request presentations or legacy run links in the app; retained child responses keep their body-free redirect route.

Text responses are indexed in full up to the request's body limit. Large JSON
uses a sparse lexical index over shared response bytes, rather than a JSON object
tree or a second fully formatted document. Pretty preserves key order, duplicate
keys, escapes and number spelling. Small documents retain a bounded materialized
presentation. Invalid JSON remains accessible as plain text. Parser depth limits
can also cause plain-text fallback; the response bytes remain available.

Scrolling stays continuous, with no pages. Very long logical lines continue onto
UTF-8-safe display rows of at most 1,024 bytes, marked with a continuation arrow.
Only visible rows become text and syntax spans. A moving logical window keeps
native pixel coordinates precise even for documents with millions of rows. The
slim scrollbar covers the whole document. Fixed-width ASCII rows also shape only
the horizontal viewport; Unicode and proportional fonts retain safe full-row
shaping. Keys, strings, numbers, literals and punctuation have distinct theme colors.
Binary hex previews retain their labeled display cap; Save original keeps all bytes.

Find runs on a worker after a short debounce, searches the full text document,
and caches up to 10,000 matches (shown as 10,000+ if more exist). It supports
matches across display continuations. Closing Find, switching response or changing
the query cancels obsolete work. Esc can cancel response presentation, and stale
preparations cannot replace the displayed run.

## Decoding, limits and original bytes

The owner approved docs/mockups/response-tools.svg on November 26, 2026, with
a **256 MiB** default body limit. Settings accepts a positive whole number of
MiB. The transport reads incrementally and stops when actual received data
exceeds that limit. The same limit applies to decoded data and each intermediate
layer in a stacked encoding. It is not an RSS limit: original and decoded bodies
are retained separately, along with application overhead.

gzip, Brotli and supported stacks decode cooperatively on the network runtime.
Original encoded bytes remain available. Unknown or malformed encodings report
an error while retaining the received body. A size-limit error is a failed run,
never a silently truncated success. Responses are displayed after completion;
live streaming/SSE remains a later milestone.

The network waterfall and status duration stop when receipt finishes. Decoding
has its own measured duration and does not inflate the download phase. Sizes
are actual body-byte counts, excluding HTTP framing/TLS overhead.

Pretty displays decoded content; Raw shows original text or hex. Copy in Raw
copies original UTF-8 text without formatting or display truncation. Binary data
uses Save original, which opens a destination dialog. Writing runs on a worker,
creates files with mode 0600, refuses existing files, and removes a newly-created
partial file on failure. No response traffic is automatically written to disk.
The native Save picker itself still needs a hands-on check; the exact-byte writer
and the native fixture export path have been exercised locally.

Copy preparation runs on a worker. For indexed large text, Copy retains the
complete source text instead of allocating a second expanded Pretty document.
Copying small Pretty responses keeps their displayed formatting. The operating
system clipboard write remains an explicit user action.

Redirect routes use separate, body-free metadata. Retained responses keep their route after earlier response bodies expire; inspect buttons are disabled for expired bodies. See [redirect flows](redirects.md) for bounded metadata retention and Auto-follow controls.

## Explicit large-response verification

`make test-large-json` runs serial 255 MiB synthetic cases locally, followed by
native controller/scene checks using disposable workspaces and a loopback server.
It generates data in memory and never saves response payloads or writes to the
clipboard. It is excluded from ordinary tests and release builds. See
[large response verification](large-response-verification.md) for measurements
and the distinction between CPU scene construction and display FPS.
