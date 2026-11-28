# Appearance, layout and everyday controls

Open **Settings → Appearance** from the gear or the command palette. Appearance is app-wide and saved in the project catalog, including when no project is open. Older catalogs keep the graphite theme and default typography.

- **Dark / Light / System:** graphite, warm paper, or the operating system's current appearance. System changes refresh the app without changing OS configuration.
- **Interface font and base size:** navigation, labels and menus; 12–22 px.
- **Editor font and size:** URLs, request fields, cURL and response text; 10–26 px.
- Choose from searchable **installed fonts**, with a sample preview. No fonts are downloaded. A missing saved font uses a system fallback and is labelled unavailable in Settings.
- On macOS, samples load in the background without blocking selection. A quiet placeholder holds their space until ready; an unavailable preview leaves the font selectable. Preview images stay in memory.
- Use the size steppers, or type a size and press Enter or move focus away. Valid pending sizes also commit on normal quit. Invalid sizes leave the last applied value intact.
- **Reset typography** restores fonts/sizes while keeping the selected theme. **Reset layout** restores pane geometry and visibility while keeping typography, theme, shortcut-hint preference and request data.

All text, syntax, selection, status, menu and dialog colours follow the active theme. Font changes update text layout, scrolling and pointer/IME coordinate calculations without replacing request text or revealing secret fields.

## Resize the work areas

Drag the subtle divider beside a region. Double-click it to reset that region. Sizes persist globally, are bounded to leave neighbours visible, and adapt to the available window space:

- Sidebar width, and the split between collections and recent runs.
- Request/response width in side-by-side mode, or height in stacked mode.
- Capture list/detail split; details stack below the list in a narrow workbench.
- Settings navigation width and the selected Flow-hop inspector height.
- Request parameter/header key/value columns, and independent response-header columns.

The native window remains resizable. Request/response layout falls back to stacked in a narrow workbench. Fields and diagnostic views fill their available region; single-line fields scroll internally. Response text scrolls continuously across the full indexed document, with long logical lines divided into bounded continuation rows. Binary previews remain capped; Save original always keeps the original bytes.

## Tabs and JSON

Drag an open request tab before another to reorder it. Right-click a tab for Close, Close others, Close to the right, Close all, or Duplicate. Middle-click closes a request tab. Every request tab may close; the collection overview remains available.

**Reopen closed tab** is available from Actions/the command palette and Command-Shift-T (Control-Shift-T on Windows/Linux). Up to 20 closed identities are kept per visited project in memory. Closing a tab keeps its request in the collection and cancels its network task. Closed-tab stacks are isolated by project and clear on restart; open tab order is saved.

The request Body editor offers **Format JSON** and **Undo format**, also reachable from the palette. Formatting is explicit and never sends a request. It runs off-thread, preserves key order, string escapes, template strings and number text, and rejects duplicate keys, invalid JSON and inputs/outputs above 2 MiB. Newer edits and project switches invalidate stale results. Undo restores the exact original text while no newer edit has replaced it. Undo data remains memory-only and clears when switching projects.

Imported GET bodies remain editable when present. Formatting does not change authentication, transport options, environment resolution or persistence redaction.

## Local verification

`make test-native` runs the disposable native workflows. The comfort workflow covers live light/dark/system modes, installed-font selection, typed size/stepper behaviour, drag-controller bounds/reset, a long-line loopback response, restart/redaction, tab lifecycle/order, JSON format/undo/stale/duplicate handling and a pending size saved on quit. The Rust suite covers bounds, serialization, contrast and formatting edge cases, including reserved-looking JSON keys and independent output budgets.

The debug script explicitly constructs native scenes because macOS can suppress
redraws for automated/occluded windows. Its font-commit check emits the same field
Blurred event used by the production subscription; it does not verify physical
focus notifications. These are controller/scene checks, not synthetic OS input
or display-FPS measurements. Physical scrolling, dragging, focus and motion feel
still need a hands-on pass.

These are native controller/render execution checks, not automated physical mouse gestures or pixel inspection. ACW-only window captures have been inspected for the font picker in dark and light modes; captures were deleted afterward. Final appearance, real dragging/typing, IME and accessibility checks remain manual; Windows/Linux native execution still requires those systems.

Settings opens as a full page, preserving the current request tabs and returning to the previous view. Reduce motion disables decorative movement and stops rotating progress icons. Turn off Translucent chrome for solid window surfaces. Native window blur is currently enabled only on macOS; other platforms keep opaque chrome. Editor and response content always stays opaque.

The drawer uses one display-frame clock and a critically damped spring for both its width and the adjacent workbench. Reversing preserves position and velocity. Expanded content and the compact rail cross-fade without a final pop; the workbench's split/stack choice stays fixed during the transition. Reduced motion makes it immediate. Capture and app Settings live in the drawer and its collapsed rail, with no duplicate header icons. Click **Recent runs** to collapse it to a heading and count; expanding restores its saved height. This preference survives restart.
