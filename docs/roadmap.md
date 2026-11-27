# ACW evolution

Keep the Rust/GPUI application responsive, understandable and visually quiet.
Use the approved neutral graphite palette (C). Do not apply corporate branding.
All development stays on the current branch, with local commits only.

## Milestones

Each feature needs failing behavior tests first, focused checks, a loopback
integration test where applicable, and `make fmt-check`, `make check`, and
`make test` before a short local commit. Do not download from public registries
or change machine configuration. Never run imported commands or scripts.

1. cURL import: safe text parser, clear unsupported-option errors, request preview
   and explicit import without sending. Complete. The owner approved neutral graphite (C) and
   focused import/environment dialogs on November 26, 2026.
2. Environments: explicit variables, validation, predictable substitution and
   secret-safe persistence; compact selector and focused editor. Complete.
3. Response handling: bounded/incremental reads, decompression with measured
   encoded/decoded sizes, background presentation, original-byte copy/save.
   Background presentation, bounded JSON formatting/history retention, incremental
   bounded reads, gzip/Brotli decoding, Pretty/Raw and original-byte saving are
   complete, with a 256 MiB default limit. Live incremental display remains open.
4. Organization: names, folders, workspaces, shared configuration and portable
   collection import/export (Bruno, Postman, OpenAPI, Hoppscotch, Yaak).
   The owner-approved first slice is complete: named requests, nested folders,
   rename, duplicate, move, remove, session undo and ACW local collection import/export.
   Foreign formats, shared configuration and multiple workspaces remain later slices.
5. Authentication: OAuth/PKCE and refresh, session cookie jars, mTLS, then
   additional auth mechanisms according to local fixtures and actual use cases.
6. Investigation: redacted saved history, status/header/JSON diffs, baselines,
   response filtering, content-aware viewers and diagnostic exports.
7. Repeatable workflows: assertions, extraction, request chaining, collection
   execution and a local CLI; sandbox design before general scripting.
8. Protocols: dedicated GraphQL tooling, SSE, WebSocket and gRPC, separately
   tested with deterministic local servers.
9. Distribution and polish: packaging, accessibility, keyboard workflows,
   startup/interaction/memory measurements and regression budgets.
10. Further scope: proxy compatibility, deterministic fault fixtures, extension
    APIs, collaboration and cross-platform delivery need concrete designs and
    owner review before choosing dependencies or external infrastructure.

Stress/load testing remains excluded. HTTPS interception and installing a local
CA remain excluded pending explicit approval. Cloud accounts, paid services and
remote synchronization are not prerequisites for any local workflow.

## Current verification

Baseline formatting and type checking passed. All 243 baseline tests passed
with loopback permission (190 library, 5 app and 48 integration tests).
The cURL milestone passed all 258 tests (202 library, 5 app, 51 integration).
The environment milestone passes all 271 tests (213 library, 5 app, 53 integration).
The presentation milestone passes all 276 tests (218 library, 5 app, 53 integration).
The response-tools milestone passes all 288 tests (223 library, 5 app, 60 integration).
The organization/collection milestone passes all 307 tests (241 library, 5 app, 61 integration).
The release/UI milestone passes all 320 tests (250 library, 5 app, 65 integration).
Native scripted checks passed for import fidelity, errors, cancellation,
stale-preview cleanup, no automatic sending, and import/send to loopback echo.
Native environment checks pass for save, cancel, validation, templated requests
to loopback and secret/reference restoration after a simulated restart.
An isolated native save/relaunch also passed: format 2, 0600 permissions,
secret-value removal and retained auth/URL variable references were verified.
Native presentation checks passed for 2 MiB responses, rapid previous/next run
selection and history eviction with a small fixture-only retention budget.
Native response controls passed for gzip/Brotli, Pretty/Raw hex, rapid mode
switching, exact original-byte fixture export, malformed encodings and both
received/decoded limit errors. Actual Save-picker interaction is unverified.
Native organization checks passed for rename/search, nested folders, duplication,
move/cycle rejection, deleting the final draft and restoring secrets through undo.
Removing an in-flight loopback request also cancelled it without a late result.
Native collection checks passed for preview, cancellation/stale-result cleanup,
additive import, environment selection, import undo and sending to loopback echo.
An isolated format-4 workspace saved and relaunched with names/folders intact,
0600 permissions, no fixture secrets and an empty session undo stack.
Native screenshots could not be captured; real typing/clicking/dragging and
visual layout remain unverified. The owner's untracked HANDOFF.md is untouched.

## Release workbench milestone

Release and development builds now have separate storage and feature paths.
`make build` packages the current-architecture native app; `make run` alone enables
examples and the Test lab. The owner approved anchored menus, app Settings,
direct environment selection, split request/response panes and collapse controls.
These are implemented, with persisted layout preferences and final-save-on-quit.
See production-readiness.md for validation and public-distribution requirements.
