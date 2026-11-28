# AGENTS.md

Guidance for coding agents working in this repository.

## Project

ACW ("Another cURL Wrapper") is a native HTTP investigation workbench written in Rust on the `gpui` UI crate (v0.2.2, package `acw`, edition 2024). It opens and times its own connections (hyper's connection API, rustls with the platform verifier, HTTP/1.1 and HTTP/2), and renders results in a GPUI window: request tabs, editors, JSON response view, timeline, connection and TLS panels, redirect handling, previous-run comparison, command palette, a capture proxy, and an in-app Test lab. The owner approved neutral graphite with warm gray emphasis on November 26, 2026 (docs/mockups/palettes.svg, option C). Do not apply UHC or Optum branding skills to ACW.

Not built (do not build unless the owner asks for the specific slice): PAC proxy evaluation, SOCKS/HTTPS proxies, HTTPS interception in Capture, saved run history. **Stress/load testing was removed at the owner's request; do not add it back.** Never display data the backend did not measure; say "not measured" or explain why a phase did not run.

## Repository layout

```
.
├── Cargo.toml / Cargo.lock   Package manifest + workspace (member: test-lab/acw-test-server)
├── Makefile                  Developer entry points (wrap cargo, all with --workspace)
├── README.md                 User-facing overview, shortcuts, what is saved
├── src/
│   ├── lib.rs                Library root: everything transport- and UI-independent (the `acw` crate)
│   ├── domain/               RequestSpec, RequestRun, Timings (+ phases), connection/TLS info, auth, redirect rules,
│   │                         history, compare, query<->params, status/label/target helpers
│   ├── backend/              HttpBackend trait; HyperBackend (own transport): connect.rs (DNS/TCP/proxy tunnel/TLS timed),
│   │                         tls.rs (rustls + OS verifier, cert parsing), pool.rs (reuse, HTTP/2 sharing),
│   │                         proxy.rs (env/explicit proxy parsing, pure), abort.rs (real cancel)
│   ├── capture/              Loopback forward proxy: entry types + replay (pure), server (hyper server, CONNECT tunnels)
│   ├── persist/              Saved workspace format, redaction (pure), Store (atomic, 0600)
│   ├── collections/          Versioned local collections; descriptor-relative bounded IO, redaction, validation
│   ├── checks/               Test lab checks: catalog + evaluation (pure)
│   ├── text/                 TextBuffer: cursor, selection, graphemes, lines, words, UTF-16 mapping (pure)
│   ├── format/               JSON pretty/highlight, body presentation, body search, size/duration/date formatting (pure)
│   ├── export/               cURL export (text only)
│   ├── palette.rs            Fuzzy matcher for the command palette (pure)
│   ├── main.rs               Thin entry: runtime, proxy from env, assets, key bindings, window
│   ├── app/                  GPUI app (binary crate)
│   │   ├── mod.rs            AcwApp state and root view
│   │   ├── request.rs        RequestDraft, AuthDraft, tabs, rows
│   │   ├── workspace.rs      Open/close/edit requests, rows, search filter
│   │   ├── fields.rs         Field creation, event handling, URL<->params sync, field roles
│   │   ├── send.rs           Send, hops, auto-follow, cancel, history stepping, copy actions
│   │   ├── settings.rs       Per-request switches and auth operations
│   │   ├── persistence.rs    Debounced save, snapshot, restore
│   │   ├── organization.rs, organization_undo.rs, duplicate.rs, collections.rs, restore_request.rs
│   │   ├── palette.rs, overlay.rs, proxy.rs, capture.rs, find.rs, lab.rs, toast.rs, actions.rs
│   │   ├── debug_script.rs   Debug builds only: scripted UI states (see below)
│   │   └── views/            One file per region (sidebar, tab_bar, request_pane, settings_tab, kv_table, response_pane,
│   │                         body, timeline, connection, tls, redirect, capture_view, overlay, status_bar, title_bar, toast)
│   └── ui/                   App-agnostic UI: theme.rs, icons.rs (inline SVG), assets.rs,
│                             components/ (button, chip, tab, checkbox, switch, kbd, empty, text_field/)
├── tests/                    Integration tests against in-process servers: transport, tls, proxy, redirects, capture,
│                             backend_get, backend_send, test_lab (+ common/)
├── test-lab/acw-test-server/ Deterministic axum server (HTTP + a self-signed HTTPS/HTTP-2 listener); `make server`
└── target/                   Build output (git-ignored)
```

Rules for placement: pure logic goes in the library with unit tests; GPUI code goes in `src/app` or `src/ui`; test servers live in `test-lab/`, never in `src/`. Keep files focused; split a file before it grows past a few hundred lines.

Test server routes: `/ok`, `/delay/<ms>`, `/echo` (any method), `/status/<code>`, `/redirect/<n>`, `/redirect-to?to=&code=`, `/redirect-loop`, `/bytes/<n>`, `/slow-body/<ms>`; HTTPS on 8443 (self-signed, h2).

## Commands

| Purpose | Command |
| --- | --- |
| List targets | `make help` |
| Run with development examples/Test lab | `make run` |
| Compile optimized native app | `make build` → `dist/ACW.app` |
| Open / verify the native build | `make run-build` / `make verify-build` |
| Run the test server (127.0.0.1:8080, :8443) | `make server` |
| Type-check workspace | `make check` |
| Run all tests | `make test` (`cargo test <substring>` for one) |
| Format / check | `make fmt` / `make fmt-check` |
| Clean | `make clean` |

Toolchain seen locally: rustc/cargo 1.100.0 (Homebrew). Clippy is not configured.

## Code style and conventions

- Format with `make fmt` before every commit. The editor-side formatter orders imports differently from `cargo fmt`; `make fmt` is the source of truth.
- Views implement `gpui::Render` and return `impl IntoElement`. Regions are methods on `AcwApp` in `src/app/views/*`; components in `src/ui/components` return `Stateful<Div>`/`Div` that the view decorates with `cx.listener(...)`.
- Colours and fonts come from `src/ui/theme.rs`; import its `rgb`/`rgba` conversions rather than GPUI conversions so light mode is honoured. Use `theme::font_mono()`, editor sizing/line-height helpers and the active UI font; `FONT_MONO` is only the platform fallback. Do not scatter new hex literals. Clickable elements need an `.id(...)`.
- Keep domain logic out of UI code. Network I/O never runs on the GPUI thread. Keyboard and mouse must call the same `AcwApp` methods (see `actions.rs`). Field events carry no window: use `with_window` (overlay.rs) when a handler needs one.
- Text editing rules live in `acw::text::TextBuffer` (tested); `ui/components/text_field` only connects them to GPUI. Programmatic `set_text` does not emit `Changed`. A field with `TextFieldStyle::secret()` draws bullets, maps offsets through the mask, and never copies.
- Animations use `with_animation`; give each animation an id that changes when it should restart.
- Vim keys are bound to the context `VimNormal && !TextField`, so typing in a field is unaffected.
- No speculative abstractions: add modules only when a feature needs them.
- cURL import lives in `src/import` (pure parser) and `src/app/curl_import.rs` (transient preview). Never execute imported commands or read referenced files. Unknown flags are rejected. Parse off the GPUI thread; discard stale previews and clear pasted commands on close. Import creates a draft and never sends it. GET bodies explicitly imported by the user must be preserved.
- Environments use `domain/environment.rs` and `RequestTemplate` for shared Send/cURL resolution. Save templates, never resolved requests. `Store::save` clears secret variable values while preserving complete safe references; Auth stores variable names only. Keep literal/mixed credentials out of persistence. Editor changes are transactional until Save. Workspace format 2 loads format 1 with empty environments.
- Response presentation runs off-thread through `RunHistory::share`; never clone full bodies on the GPUI thread. Swap the displayed run/body together and discard superseded tasks. History has a 64 MiB body-byte retention budget plus the 50-run cap, always retaining the newest run. Large response text uses `format/document.rs` sparse indexing over shared bytes, with 1,024-byte UTF-8-safe continuation rows and continuous rebased scrolling (`domain/layout/scroll.rs`); do not materialize a full JSON tree or Pretty string. Search is cancellable, off-thread and capped at 10,000 results. Response controls follow the approved response-tools.svg with a 256 MiB per-request received/decoded body limit. `make test-large-json` explicitly runs synthetic local payload checks, outside normal tests and the release app.
- Response decoding lives in `backend/response.rs`. Keep original and decoded bytes distinct, limit each decoding layer, and keep decoding duration out of network timings. Raw/Pretty presentation swaps mode and body atomically. Saving originals requires an explicit destination and uses the worker-thread create-new/0600 writer. Workspace format 3 adds the response limit (older formats default to 256 MiB). Live streaming is not implemented yet.
- macOS font previews use the single CoreText worker in `app/font_previews.rs` / `ui/font_preview`, with the pure bounded cache in `domain/appearance/font_previews.rs`. Keep the 8 MiB/192-entry cache, 24-key queue, scale/color keys and explicit GPUI image eviction. Notify only the font-list region on completion. Do not load each preview family through GPUI on the UI thread. Other platforms retain live GPUI previews.
- App settings use a separate main tab (General/Appearance/Network/About); request-specific switches stay under Options. Format 6 supports empty projects and zero open tabs. Global display preferences now live in the project catalog. Side-by-side panes fall back to stacked below 720 px of available workbench width; a collapsed sidebar stays 44 px wide. All resize gestures/reset use `domain/layout/resize.rs` and `app/resize.rs`. Appearance lives in the catalog and updates renderer metrics, with installed-font selection only. See `docs/appearance-and-layout.md`.
- The `dev-lab` Cargo feature alone compiles sample seeding and Test lab UI. `make run` enables it; `make build` excludes it and verifies the bundle. Release/development data are separate, with read-only legacy migration.
- Save through ordered `Store::save_at_revision`; never reuse a fixed temporary filename. Normal Quit/window-close waits for a worker save; platform shutdown has GPUI’s bounded best-effort fallback.
- Collection import/export stays explicit and local. Keep request filenames based on stable IDs, redact every export, reject unsafe/unlisted files, and never overwrite existing destinations. Import is additive, with no automatic sends. Undo is bounded and memory-only. See `docs/local-collections.md`.
- Tests: `#[cfg(test)] mod tests` beside pure logic; integration tests use `acw_test_server::{spawn_ephemeral, spawn_tls_ephemeral}` and loopback fake proxies, and must never target external hosts (not even DNS lookups).

Projects use `src/projects` for the small catalog and `src/app/projects.rs` / `project_state.rs` for lazy workspace switching. Root folders are collections; never leave real requests unfiled. Keep credentials in suspended in-memory sessions, reject cross-project/stale drops, and flush all visited projects on quit. Catalog corruption disables saving rather than replacing the file. See `docs/projects.md` and `docs/cross-platform.md`; Windows/Linux native validation remains outstanding.

JSON request formatting is explicit and off-thread, bounded to 2 MiB input/output, and preserves lexical values. Reject duplicate keys, discard stale edits/project switches, keep format undo memory-only, and never send as part of formatting. Closed tabs are bounded identities per suspended project, never request snapshots on disk. Response indexing selects a bounded measurement row off-thread; native font shaping of that row is cached per document/font revision. Drawer geometry uses a single GPUI animation frame driver and the pure spring in `domain/layout/motion.rs`; do not add a fixed-rate animation timer.

## Secrets (important)

- Nothing secret reaches disk. `Store::save` always redacts (`persist/redact.rs`); the saved format has no field for passwords, tokens, or API key values. Add any new secret-bearing field to the redaction rules and its test.
- `Auth`, `ProxyEndpoint` print `<hidden>` in `Debug`. Keep it that way for new credential types.
- Capture shows secret header values masked until "Show secrets" is pressed. Captures are memory-only.
- cURL view/copy shows header values exactly as sent; treat the clipboard accordingly.

## Verifying UI changes

`make run` opens a native window. Static layout can be checked from a screenshot:

1. Build development fixtures: `make build-dev` (a stale `acw-test-server` binary lacks new routes).
2. The app starts at the project picker. Use `pselect:<index>` to open a fixture project before request-oriented scripted steps. `make test-native` uses disposable projects and tests creation/switching, drag/drop controllers, undo, restart and redaction. The comfort workflow also checks themes/fonts, region resizing, tab tools and JSON formatting. Real mouse dragging still needs owner validation. Debug builds read `ACW_DEBUG_SCRIPT` (see `src/app/debug_script.rs`), for example `send;wait:900;rtab:timeline`. Steps include `send`, `open:<n>`, `rtab:`/`qtab:`, `authkind:`/`authuser:`/`authpass:`, `palette`, `palettetype:`, `settings`, `capture`/`capstart`/`capselect`, `find:`, `vim`, `down:`, `method:`, `toggle*`. Saving is off during a debug script unless `ACW_DATA_DIR` is set.
3. Capture only the ACW window (`screencapture -l <window id>`, id from `CGWindowListCopyWindowInfo`); never capture the full screen, since other apps are visible. Delete captures afterward.
4. Synthetic key and mouse events do not reach the app (no accessibility permission); do not try to grant it. Say plainly what was and was not seen. Animations and real typing, clicking, and dragging cannot be verified from screenshots; the owner tests those.
5. To exercise capture, run `curl -x http://127.0.0.1:<port> ...` against the proxy while the app runs.

## Working agreements (from the project owner)

- Work on branch `v1`. `main` tracks `origin/main`; do not switch branches or rewrite history unless asked.
- **Never push** (`git push`) and do not open PRs or touch remotes. Commits stay local.
- Make small, verified changes and commit after each one with a short imperative subject. Do not batch unrelated work.
- Before a commit: `make fmt-check`, `make check`, `make test`, and inspect `git diff --cached`.
- For visual or layout changes, show a mockup first and get confirmation before editing UI code (one consolidated mockup for several surfaces is fine).
- Ask before large or ambiguous changes; the owner prefers verifying each milestone personally.

## Gotchas

- **Text rendering depends on `font-kit`.** Keep `font-kit` on the macOS `gpui` dependency, or labels disappear. The owner approved native Metal on November 27, 2026 after an isolated renderer comparison and eight native workflows. macOS uses `["font-kit", "runtime_shaders"]`; runtime shader compilation avoids requiring the Metal CLI toolchain. Do not re-enable Blade without comparative evidence.
- `gpui` uses target-specific features with `default-features = false`: macOS font-kit/native Metal, Linux X11/Wayland, Windows manifest/backend. Desktop is the default feature; headless checks use `--no-default-features`. Do not bump the version casually; it is pre-1.0 and needs every call site re-checked.
- **Do not use `cargo add`.** On this corporate laptop the global Cargo config makes a private mirror the default registry, so `cargo add` writes `registry = "<alias>"` into `Cargo.toml`, which breaks other machines, duplicates crates, and leaks mirror URLs into `Cargo.lock`. Edit `Cargo.toml` by hand. After any dependency change verify `grep -c centraluhg Cargo.lock` is `0` and there is one `tokio`. Never add registry URLs, aliases, tokens, proxies, or `.cargo/config.toml` to the repo.
- Commits `f8ab114`..`1a36a62` contain mirror URLs in `Cargo.lock` from before this was understood; they are local-only and were not rewritten.
- **Network on this machine:** Zscaler is transparent and the system uses a PAC file (not evaluated). Direct HTTPS works; use an explicit or environment HTTP proxy only if needed. TLS verification goes through the OS verifier (`rustls-platform-verifier`), so the keychain's roots apply.
- Loopback targets never use a proxy. A HEAD response has no body by definition (tests must not parse one).
- Dropping a Tokio `JoinHandle` only detaches a task; cancellation must go through `AbortOnDrop`. A tunnel or capture entry is recorded when it ends.
- **Never commit:** `target/`, credentials, `.env` files, real captured requests/responses (HAR, cookies, `Authorization`), or local machine paths. Do not send source, traffic, or credentials to external services.
- The test server and the capture proxy bind to loopback only.
