# Another cURL Wrapper (ACW)

A native HTTP investigation workbench written in Rust on [GPUI](https://gpui.rs).
macOS is locally validated; Linux and Windows build paths are configured and await native validation. See [platform builds and requirements](docs/cross-platform.md).
Send a request, then see exactly what came back and where the time went.

## What it does

**Projects**
- Start with a searchable recent-project picker. Organize work as projects → collections → named HTTP requests, with optional folders.
- Drag requests to reorder/move them, use compact row menus, and undo organization changes. Move projects to recoverable Trash from their `···` menu; restore them from the picker’s Trash view. Every request tab can close, leaving a collection overview. See [projects and storage](docs/projects.md).

**Requests**
- Side-by-side request and response panes with independent scrolling, a stacked layout, collapsible panes/sidebar and saved layout preferences. Tabs, a method picker (GET, POST, PUT, PATCH, DELETE, HEAD, OPTIONS), and an editable URL.
- **Params**, **Headers**, **Body**, **Auth**, and per-request **Settings** tabs. Params stay in sync with the URL's query both ways.
- **Body modes**: None, JSON, Text, XML, URL-encoded forms, multipart fields/files, and binary uploads. Drafts survive mode changes. Files stream in 64 KiB chunks; native file selection and file drops are session-only. JSON/XML get syntax colors and background checks; `{{` suggests environment names without exposing values. See [body editing and upload behavior](docs/request-bodies.md).
- **Auth**: None, Basic, Bearer, or an API key in a header or query parameter. Password and token fields show bullets and can't be copied.
- **Settings** per request: TLS verification, redirect following, timeout and response body limit (256 MiB by default, separately for received and decoded bodies).
- A live **cURL** view and one-key copy. cURL is only ever shown as text; nothing is executed from it.
- **Import cURL** (⌘⇧I or command palette): paste, preview, and create a request without sending. Unsupported options are reported. The pasted command is cleared on close.
- **Shared authentication**: open Project settings from a project’s menu or Collection settings from its menu. New requests inherit: explicit request auth → collection auth → project auth. Choose No auth to stop inheritance. Settings are transactional; literal credentials stay in memory. Older requests keep their explicit choice.
- **Environments**: named variables for URLs, headers, bodies and auth. Choose an environment from the title bar; use `{{name}}` in a field. Secret values remain in memory. See [environment behavior](docs/environments.md).

**Responses**
- Status, size, timing, and HTTP version (HTTP/1.1 or HTTP/2). JSON uses theme-aware syntax colors and a continuous virtualized viewer across the full body. Very long lines use bounded continuation rows; horizontal scrolling remains available.
- A **Timeline** of every phase: DNS, TCP, TLS, waiting, download. A phase that did not run says why (for example "reused connection"); nothing is estimated.
- A **TLS** tab: protocol version, cipher, the certificate chain with validity and expiry warnings, and whether verification was skipped. Shows corporate inspection CAs for what they are.
- A **Connection** panel (address, new or reused connection, proxy) and a deterministic **previous run** comparison that names the phase behind a change.
- **Redirects**: the response’s Flow tab beside Connection shows the original URL, every recorded hop and final destination, statuses/methods and measured times. Click any hop for its retained timing details; open a retained response explicitly. Enable Auto-follow in request Settings, then Send/Follow to walk up to 10 redirects. Cross-origin redirects drop Authorization, Cookie and Proxy-Authorization headers. See [redirect flows](docs/redirects.md).
- **Find** in the body (⌘⇧F) with match counting, and optional **Vim-style navigation** (see below).
- Real cancel: Esc aborts the network task, not just the UI.
- Response text is prepared off the UI thread. In-memory history keeps up to 50 runs within a 64 MiB payload budget (the newest run is always retained). See [response handling](docs/response-handling.md).
- **gzip/Brotli decoding** retains the original body and shows received/decoded sizes and measured decoding time. **Raw** shows original text or hex; **Save original…** writes the original bytes to a destination you choose. Existing files are not overwritten.

**Around the requests**
- **Pointer menus**: compact rows beside the request/folder, with compact create and overflow controls. The command palette (⌘K) remains available.
- **Appearance and settings**: a full-page Settings view with light/dark/system modes, searchable installed fonts and independent interface/editor sizes. Sidebar, recent runs, editors, capture details, settings navigation and key/value columns resize and remember their sizes. Double-click a divider to reset it. See [appearance and layout](docs/appearance-and-layout.md). Shortcut hints remain optional. Reduced motion keeps transitions nearly instant; translucent window chrome can be disabled. Native blur is currently enabled on macOS, with solid chrome elsewhere.
- **Capture**: a loopback-only proxy. Point a program's `http_proxy` at it to record its plain-HTTP requests in full and replay them as new requests. HTTPS passes through as an encrypted tunnel, and only its host, size, and time are shown.
- **Tab tools**: drag to reorder, middle-click to close, or use the tab menu to close others/right/all. Reopen a closed tab with ⌘⇧T; closed-tab memory stays per project.
- **JSON body tools**: format explicitly without sending, then undo. Invalid/duplicate keys and stale results preserve the original/newer body.
- **Organization**: name requests, nest folders, and rename, duplicate, move or delete from each row’s `···` menu. Deletion previews its scope and asks for confirmation. Search includes names, URLs and folder paths. Undo the last 20 organization changes from the palette/menu or ⌘Z outside text fields; undo stays in memory until quit.
- **Local collections**: import a folder with a preview, or export all requests/a folder from `···` or the palette. Imports add drafts without sending; exports strip secrets and refuse existing destinations. See [collection format and limits](docs/local-collections.md).
- **Persistence**: requests, open tabs, and layout are saved and restored. **Secrets are never written** (see below).
- **Proxy** for external hosts: from the environment, or set in Settings (⌘,).
- Development builds (`make run`) include a **Test lab** and sample requests. Release builds exclude both.

Not built: evaluating PAC proxy files (explicit and environment HTTP proxies work), HTTPS interception in Capture, saved run history, and SOCKS or HTTPS proxies.

## Run it

```sh
make build       # optimized native package for the current OS in dist/
make run-build   # open the built app
make verify-build
```

For local development and the example requests:

```sh
make server      # loopback fixtures, separate terminal
make run         # development workspace, examples and Test lab
```

`make build` does not seed `/ok`, `/echo` or other test endpoints. The release
workspace retains your requests. Existing starter fixtures are excluded during
read-only migration from the old shared workspace; the original file stays intact.
Builds use two compile jobs by default (`BUILD_JOBS` can override this). Local
ad-hoc signing needs no signing identity; public distribution needs Developer ID
signing/notarization and the other checks in [release readiness](docs/production-readiness.md).

## Keyboard

Use Control instead of Command on Windows/Linux. All common actions also have pointer controls.

| Keys | Action |
| --- | --- |
| ⌘↵ | Send |
| Esc | Close an overlay or the find bar, otherwise cancel the request |
| ⌘K | Command palette |
| ⌘, | App settings |
| ⌘L / ⌘F | Focus the URL / search requests |
| ⌘⇧F | Find in the response body |
| ⌘T / ⌘W | New request / close tab |
| ⌘⇧T | Reopen closed request tab |
| ⌘Z (outside text fields) | Undo an organization change |
| ⌘⇧C | Copy as cURL |
| ⌘⇧I | Import cURL (⌘↵ imports the preview without sending) |
| ⌘[ / ⌘] | Previous / next run of this request |
| ⌘Q | Quit |

**Vim navigation** (palette: "Toggle Vim navigation"; the setting is saved) applies when no text field has focus and shows `-- NORMAL --` in the status bar:
`j` `k` move the line cursor, `ctrl-d` `ctrl-u` half a page, `gg` `G` top and bottom, `/` find, `n` `N` next and previous match, `h` `l` previous and next response tab, `i` focus the URL, Esc leaves a text field.

## What is saved, and what is not

The release catalog and global app preferences are saved in the OS-native ACW data directory under `Release/projects.json`; individual workspaces use `Release/projects/<id>/workspace.json`. Development uses a separate `Development` directory. See [native data paths](docs/cross-platform.md). Autosave coalesces edits, orders background writes and uses unique private atomic temporary files. Normal quit waits for all visited projects and catalog changes to save. Set `ACW_DATA_DIR` to keep data elsewhere, or `ACW_NO_SAVE=1` to turn saving off.

Never written to disk: auth passwords, tokens, and API key values; values of headers and query parameters whose names look secret (Authorization, Cookie, `token`, `api_key`, and similar); credentials inside URLs; secret-looking fields in JSON and form bodies; the proxy setting; captured traffic; run history. A file that cannot be read is kept as a `.bak` rather than overwritten.

Request names, stable IDs and the folder tree are saved. Older workspaces migrate automatically.
Environment definitions and safe variable references are saved. Secret variable
values clear on restart; requests that need them wait for you to re-enter them.
Layout, pane/sidebar visibility and shortcut-hint preferences are also saved.
Explicit response exports are separate from workspace saving: they write the
chosen original body with private file permissions. Responses are never saved
automatically.

## Development

```sh
make help
make check       # type-check the app and the test server
make test        # unit, app, and integration tests
make test-native # disposable native controller and restart workflows
make test-native-scroll # offline native wheel, bounds, focus and scroll-performance audit
make test-large-json # explicit serial 255 MiB local fixtures; not part of normal tests
make fmt         # format (make fmt-check to only check)
```

Dependencies come from the machine's configured Cargo registry; the repository never records a registry URL or alias.
HTTPS verification uses the operating system's trust store (so the keychain's roots apply, including any corporate CA). The test server and the capture proxy bind to loopback only.

See [AGENTS.md](AGENTS.md) for the code layout, conventions, and gotchas.

The [evolution roadmap](docs/roadmap.md) tracks upcoming milestones. See
[cURL import](docs/curl-import.md) for supported syntax and limitations.

Native scrolling coverage and measured limitations are documented in [scrolling verification](docs/scrolling-verification.md).
