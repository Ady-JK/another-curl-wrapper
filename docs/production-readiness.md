# Release readiness and UI polish

Owner-approved direction, November 26, 2026: neutral graphite; anchored menus;
a full-page app Settings view; direct environment selection; side-by-side request
and response panes; collapsible panes and sidebar. The later approved
project-picker design adds projects, named collections/requests, drag/drop,
zero-open-tab overviews and compact icon layout controls. Keyboard shortcuts remain
available, with their visible hints optional. See mockups/production-polish.png.

## Findings from the local clones

- Yaak: `tmp/yaak/apps/yaak-client/lib/contextMenu.ts` anchors menus to their
  trigger; `components/EnvironmentActionsDropdown.tsx` offers direct selection
  with a separate Manage action. `components/Settings/Settings.tsx` groups app
  settings by category.
- Bruno: `tmp/bruno/packages/bruno-app/src/ui/ContextMenu/index.js` places menus
  at the pointer; `components/Preferences/index.js` separates General, Display,
  Proxy and other application preferences.
- Hoppscotch: `tmp/hoppscotch/packages/hoppscotch-common/src/pages/settings.vue`
  gives application configuration its own page, outside the request editor.

ACW adopts these interaction patterns in native GPUI, without adding the web
stacks or copying project code. Compact anchored menus, direct environment selection and a quieter footer replace
the original stacked button menus, arrow navigation and shortcut-heavy footer. Request transport settings stay per request.

## Native builds

- `make run`: development feature enabled, local sample requests and Test lab.
- `make build-dev`: builds that development app and the loopback fixture server.
- `make build`: optimized native binary and `dist/ACW.app`, current Mac architecture.
- `make verify-build`: checks plist, local ad-hoc signature and release build metadata.
- `make run-build`: opens the built app without enabling development features.

Build jobs default to two; override `BUILD_JOBS` explicitly when appropriate.
No tools or packages are installed and no registry configuration changes.
The bundle contains the executable and links only system dynamic libraries;
packaging refuses other dynamic dependencies and unrelated existing app folders.
Ad-hoc signing is local and does not use a signing identity or network service.
The minimum OS metadata comes from the linked binary; older OS support is not
claimed without testing it. The bundle identifier is `dev.acw.desktop`.

Development and release workspaces are under `ACW/Development` and `ACW/Release`
inside the OS-native ACW data directory. See [platform builds](cross-platform.md)
for Linux and Windows packaging paths and validation limits. `ACW_DATA_DIR` remains an explicit override for tests.
Release startup reads the old shared workspace without changing it, preserves
user drafts and filters exact untouched starter fixtures. Original data remains
available for recovery; local targets the user named or edited are retained.

## Before distributing publicly

A local native build does not establish public-distribution readiness. Remaining
owner decisions and verification include the project license, dependency license
review, final app identity/icon, Apple Developer ID signing and notarization,
target macOS/architecture support, and manual keyboard, pointer, accessibility
and rendering checks. No signing credentials or external publication are needed
for this local milestone. Live streaming and the roadmap's other features remain
separate scope; unsupported functionality should stay clearly described.

## Implemented interactions

The request and response panes default to side by side. Both support independent
scrolling and collapse/expand; the stacked arrangement remains selectable and is
used automatically in a narrow workbench. The sidebar collapses to a compact rail.
Connection/comparison details have their own response tab so bodies keep the full
response width. App settings occupy a dedicated full page, while each request keeps
its Options tab. Projects use workspace format 6; global layout and hint
preferences are saved in the project catalog even without an active project.

The title-bar environment control opens a direct picker; Manage opens a list and
variable editor. Item menus are anchored, use compact icon rows and separators,
and close on outside click or Escape. New and Actions expose common operations
without requiring a keyboard shortcut. The footer reports actual save state.

Autosave uses unique private temporary files and monotonic revisions to prevent
stale writes. Normal application Quit/window-close awaits a final background save;
on a write error ACW stays open. Platform-forced shutdown uses GPUI's bounded
best-effort quit observer; a crash/forced kill cannot guarantee pending edits.

## Verification

Formatting, both compile-feature paths and all 361 tests pass locally (288
library, 8 app and 65 integration). Native scripted checks cover startup modes,
menus, app-settings sections, pane/sidebar collapse, environment selection,
a 2 MiB loopback response in both layouts and the Connection tab. An immediate
quit before the 800 ms debounce saved preferences that survived a real relaunch.
Native single-window capture was attempted and macOS refused it; final appearance,
real typing/clicking/dragging and native picker interaction remain manual checks.


The project milestone adds a repeatable `make test-native` workflow with disposable
application data. It verifies project creation, request naming/duplication,
collection moves, drag/drop controllers, undo order, zero tabs, cross-project
isolation, global preferences and redaction across real process restarts. The
picker loads catalog metadata first, with workspace bodies loaded on selection;
collection overview rows are virtualized. Actual pointer gestures and Windows/
Linux execution remain separate native validation requirements.

The final Apple Silicon release bundle builds with `make build` and passes local
plist/signature/build-flavor verification. It reports `debug=false` and
`development_tools=false`. Windows-style root parsing is tested as pure logic
(including drive-relative rejection and UNC/profile fallback) on this Mac.


## Appearance and resize milestone

The approved `mockups/appearance-resizing.png` adds graphite/light/system themes,
installed-font selection and independent interface/editor sizes. Main pane,
sidebar/history, capture, settings-navigation and request/response key/value
splits are draggable and reset on double-click. App settings and typed size
inputs survive normal quit; invalid values preserve the last applied choice.

Tab menus, middle-click close, reorder and per-project reopen stacks complement
zero-open-tab overviews. JSON formatting/undo runs off-thread and preserves
lexical data, rejects duplicate keys and discards stale results. Long response
lines scroll horizontally using body measurement prepared off-thread. See
[appearance and layout](appearance-and-layout.md) for limits and manual checks.

The native comfort workflow verifies live modes/font metrics, typed size blur/
steppers, pending input on quit, resize/reset and restart/redaction. It also
renders a real loopback response with a long line and exercises the tab and JSON
controller paths. These checks do not establish physical mouse or pixel QA.

## Chrome and recovery milestone

Approved `mockups/chrome-project-dialogs.png`: compact project/environment toolbar, balanced icon controls, centered naming/creation dialogs with horizontal action footers, and full-page Settings with an explicit return path. Entry transitions use short fades/slides; Reduce motion stops rotating icons and makes finite transitions nearly instant. Native blur is limited to macOS window chrome and can be disabled. Request/response surfaces stay solid. Other platforms use solid chrome.

Project menus expose recoverable, persistent Trash and Restore. Request/collection/folder deletion previews its scope and keeps session Undo. The catalog retains stable workspace paths, so removal cannot race with background workspace writes. Pending project-load results are rejected after removal. See [projects](projects.md) for recovery and retention details.

This milestone passes 351 Rust tests, 343 headless tests, and all four native controller/restart workflows on this Mac. Full-page Settings return behavior, empty-name validation, reduced-motion/solid-chrome persistence and typography reset are covered alongside the deletion checks. Pixel appearance, fluidity during physical input, and Windows/Linux execution still require manual/native validation.

## Redirect flow milestone

The approved `mockups/redirect-flow.png` adds a Redirects response tab, retained-hop inspection and visible per-request Auto-follow switches. Lightweight bounded metadata preserves the route across response-body eviction. Failed/blocked/canceled chains retain their available evidence without claiming a successful final destination; total time is explicitly a sum of request durations. See [redirect flows](redirects.md). Local native workflows now include a dedicated redirect fixture server and restart checks.

Redirect verification passes 357 Rust tests, 349 headless tests and five native workflows on this Mac, including restart/redaction, canceled late-result rejection, exact network counts when inspecting hops, and POST conversion/body-preservation checks. Physical pointer/pixel QA and Windows/Linux runtime validation remain unverified.

## Compact Flow and scrolling milestone

Approved `mockups/flow-refinement.png`: redirect count beside the HTTP protocol, Flow immediately after Connection, Auto-follow only under request Settings, and compact clickable hop rows. A resizable/collapsible inspector retains full URL and real phase evidence independently of response-body retention. Completed flows have no extra banner or duplicate View flow button.

The virtual list builds only visible rows and reuses prepared URL/phase/duration labels. A persistent handle preserves scroll state through selection and response inspection; font changes remeasure uniform row geometry. The local 64-row fixture rendered seven visible rows at default size and verified bottom reachability and cache reuse, then exercised large fonts, expired-hop selection, size persistence and project isolation. Physical scrolling/pixel validation remains manual.

This milestone passes 361 Rust tests, 353 headless tests, and all six native controller/restart workflows on this Mac. The virtualization fixture verifies rendering scope and state reuse; it does not establish a physical-trackpad frame-rate guarantee.

## Flow navigation and shared-auth milestone

Approved `mockups/shared-auth-navigation.png`: full-width Flow rows with right-aligned durations/bars, downward route arrows, no duplicate Start/Final summary, collapsible Recent runs, and one Capture/Settings entry in the drawer (also available in its rail). A finite 180 ms drawer transition shares its extent with request/response geometry, supports reversal, and becomes immediate under Reduced motion.

Project and collection settings add transactional shared authentication. New requests inherit; explicit request auth wins over collection auth, then project auth. Explicit No auth stops inheritance. Scope secrets remain in memory; format 7 saves only metadata/whole variable references and keeps old requests explicit. Local collection exports materialize safe per-request choices, and imports cannot silently use destination credentials.

Local verification: 370 Rust tests (297 library, 8 app, 65 integration), 362 headless tests, and seven native workflow scripts. Native checks include measured Flow child bounds with short/long URLs, long method labels, large fonts, narrow/wide windows, virtualized scrolling, drawer intermediate/reversed/reduced-motion states, Recent runs persistence, and real loopback requests for auth precedence plus all editor forms/cancellation, move/duplicate/delete/undo, project isolation and restart redaction. Release packaging still excludes development tools. Physical pointer/trackpad feel, pixel inspection, and Windows/Linux native execution remain unverified on this Mac.
## Continuous full-response viewing and drawer motion

The November 27 refinement follows `mockups/large-json-motion.svg`, with the
owner's requested continuous scrolling instead of pages. Large JSON shares the
received/decoded buffer, uses sparse indexing, preserves lexical data and shapes
bounded visible text with theme-aware syntax colors. Search/preparation stay on
workers, stale work is canceled, and a global scrollbar reaches the whole body.
Drawer motion uses a single display-frame driver and a reversible spring, with
rail/content cross-fading and stable workbench layout during the transition.

Local verification passed 387 ordinary Rust tests, 376 headless tests, seven
native controller/restart workflows, four explicit optimized 255 MiB tests, and
four native 255 MiB payload workflows. The macOS package passed release metadata,
signature and development-tool exclusion checks. Enlarged-font debug scene cost
remains higher; physical input, display FPS and Windows/Linux runtime behavior
remain unverified. See [measurements and limitations](large-response-verification.md).
