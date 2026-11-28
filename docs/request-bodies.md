# Request bodies and uploads

Owner-approved design: [body modes and editor assistance](mockups/request-bodies.svg).
Keep one Body tab, a compact mode selector, contextual form/file controls, and
existing independent request/response scrolling. File selections are session-only;
paths and file contents must never enter workspaces or collection exports.

## Body assembly foundation

`domain::body` provides None, Text, JSON, XML, URL-encoded, multipart and binary
body descriptions. Legacy text defaults add no media type and preserve bytes.
Explicitly selecting a mode supplies its default media type. Mode changes retain
inactive form and attachment drafts; None sends none of them.

Form variables resolve before URL encoding. Ordered duplicate keys and empty
values survive. Multipart uses a random boundary, CRLF framing, escaped field
names, encoded filenames and exact checked content lengths. Only basenames appear
in multipart headers. File segments retain metadata rather than loading payloads.
An enabled attachment requires a selected file. Disabled fields do not resolve
variables or require files.

Explicit text media types take precedence. A bare multipart media type receives
the generated boundary; conflicting boundaries, duplicate media types, incorrect
Content-Length and manual Transfer-Encoding are reported rather than silently
sending inconsistent framing. Neither JSON mode nor XML mode reformats or rejects
intentionally invalid payload text; formatting remains explicit.

Body-settings serialization omits every selected file, including inactive drafts.
On restoration, file rows remain identifiable but require reselection. Workspace
redaction must also cover text values in every mode, including inactive fields.

The assembler performs no file IO and executes no commands. The streamed
transport and native controls are described below. Choosing a mode sends nothing.

## Streamed transport milestone

Binary and multipart file segments now use asynchronous file IO with a maximum
64 KiB read/frame. File metadata is checked before opening a network connection;
missing, changed or non-regular files produce a path-free error. Empty files have
an explicit zero content length. Copies/retries retain file descriptions, never
file contents. The existing response/history byte budgets count retained text
parts rather than pretending that file payloads are stored in history.

Cancel/timeout stops further reads through the request's cancellation guard.
Read progress counts bytes read from selected files, not bytes acknowledged by a
server. Local file-open/metadata preparation is excluded from network timings.
Same-origin 307/308 redirects reopen and replay selected files; 302/303 method
changes discard the upload. Redirects that would forward a selected file to a
different origin are blocked: review the destination and Send explicitly.

cURL previews/copy never read a file. Binary exports use `--data-binary`; multipart
exports use literal `--form-string` values and quoted file references, allowing
cURL to choose its own boundary/length. Unrepresentable binary inline data or
ambiguous form arguments produce an error instead of a lossy command. These file
arguments are export-only: imported file arguments remain unsupported and never
open local files.

Verification includes exact binary/multipart bytes over loopback, HTTP/2,
backpressure cancellation, missing/changed files, empty files and redirects.
`make test-large-upload` explicitly checks a generated sparse 255 MiB file outside
normal tests and the product UI. No new crate was downloaded; the existing Tokio
dependency enables its filesystem feature. The cached XML parser is now a direct
dependency; the lockfile keeps public Cargo source identifiers.

## Workspace safety and editing checks

Workspace format 8 adds optional body settings. Older requests keep their raw
body behavior. All inactive form drafts are redacted too; dynamic field names
cannot cause literal credentials to bypass redaction. Selected file objects are
removed as well as skipped by serialization. Structured forms are bounded to
1,000 rows per mode before import/restoration creates native controls.

XML redaction uses the already cached roxmltree parser with DTD/entity processing
disabled, a 2 MiB input budget and a node budget. Sensitive element contents and
attributes are cleared while safe lexical formatting is retained. Malformed or
unsupported typed XML, and malformed typed JSON, stay in memory; they are not
written as unredactable fragments. A whole safe variable reference is retained.
Body checks never prevent intentionally malformed content from being sent.

Request-editor helpers return bounded JSON/XML diagnostics and variable-name
completion ranges without evaluating code, reading files or exposing secret
values. Diagnostics run on a worker after a 180 ms debounce, discard stale edits
and project switches, and pause above 2 MiB. Coloring processes visible lines
only, with a 16 KiB per-line lexical budget; longer lines stay editable in plain
color. XML coloring is lexical, with line-local tag/attribute context. Neither
checking nor coloring changes bytes sent.

## Native controls

Choose a mode from the Body tab's compact menu. JSON offers explicit Format and
Undo; it preserves numeric spelling and rejects duplicate keys when formatting.
Names after `{{` open a small environment-name suggestion list; click a name to
insert it. Secret suggestions show only their names. Diagnostics show line and
column without echoing values. Invalid typed JSON/XML is memory-only until it can
be safely redacted. For XML, DTDs, excessive nesting/nodes and documents above the
redaction budget are also memory-only.

Forms keep ordered, enabled/disabled rows and duplicate names. The plus icon adds
a field; the row's cross removes it. Multipart rows choose Text or File, with
native Browse and single-file drop support. Only basename/size appear in the
editor. The Headers tab can override the displayed media type. Invalid framing
produces an error before sending. Form lists render only visible rows and share
continuous pixel scrolling with the rest of the app; the add control stays in
the heading so compact panes retain a usable viewport.

Selecting or dropping inspects metadata on a worker; only Send opens file data.
A measured read counter is shown while sending, using the existing animation
frame scheduling. It counts filesystem reads, not server receipt. Cancel stops
further reads. Changing projects invalidates pending selections, and duplicate/
undo keeps independent fields and session-only selections. Missing files after
restart must be reselected; saved workspaces and exports contain no file path or
file bytes. Existing request bodies, environments, inherited auth and redirects
continue through the same request builder.

## Local verification

`make test` covers assembly, encoding, headers, redaction, upload transport and
cURL exports. `make test-native` includes the disposable body-authoring workflow
in `scripts/test-native-bodies.py`: JSON, duplicate-key forms, multipart and
binary reach a loopback server byte-for-byte; draft preservation, virtualization,
completion, duplicate/undo, stale selections and save/restart are checked too.
`make test-native-scroll` includes both new form lists at all three window sizes,
in dark mode and light mode with larger fonts. This dispatches GPUI wheel events
and records scene construction; it does not measure physical display FPS.
`make test-large-upload` explicitly sends a generated 255 MiB file with bounded
reads. Test payloads and application data are temporary and local.

The macOS native picker dialog and physical drag/drop still need owner input
validation because accessibility input is unavailable here. Windows/Linux native
validation remains outstanding; no toolchain or registry was changed.

### Verification record — November 27, 2026

- 433 workspace tests passed; formatting and both standard/development checks passed.
- All eight native workflows passed. Body authoring verifies exact JSON/form/
  multipart/binary wire bytes, preserved drafts, completion, duplicate/undo,
  pending-selection cancellation and restart redaction. Deletion while a file
  inspection is pending is covered by the final body/removal rerun.
- The explicit 255 MiB upload sent 267,386,880 bytes; the largest observed file
  read was 65,536 bytes.
- The wheel-dispatch audit passed 324 surface cases and 966 wheel batches across
  three sizes and two theme/font configurations. New coverage includes JSON/XML
  authoring, both form types and compact binary controls. It caught a zero-height
  compact form viewport, which was corrected before the passing rerun. Cached
  region invalidation checks passed too. Reports remain ignored under `target/`.

These are local correctness/layout/scene checks. They do not establish hardware
presentation FPS or real mouse/trackpad input quality. ACW-only screenshot capture
was unavailable in this session; no screen-recording/accessibility permissions
were changed. The picker, physical file drops and Windows/Linux still require
native owner validation.
