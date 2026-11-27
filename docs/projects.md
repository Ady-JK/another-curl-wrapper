# Projects and collections

ACW opens with a project picker, showing recent projects, request/collection counts and search. Create, rename or move a project to Trash from its row menu. Project names never become filesystem paths. Select a project to open its saved workspace; requests and bodies are loaded lazily rather than loading every project at launch.

The explorer contains **projects → collections → named HTTP requests**. Collections can also contain folders. Use a row's menu to rename, duplicate, move, export or delete items. Delete shows a centered confirmation with the affected scope; Undo stays in memory until quit. Collection names are independent of URLs and request IDs. Selecting a collection shows its overview; it does not close request tabs. Every request tab can close, leaving the overview visible.

Drag a request above another request to reorder it, or onto a collection/folder to move it to the end. Drag a collection or folder onto the small insertion area before a sibling to reorder it. Folders may move between folders/collections, subject to the depth/cycle rules. Collections remain at the project root. The drag preview carries identities and labels only; it contains no request body, headers or credentials. Cross-project and stale drops are rejected. Undo restores both parent and ordering.

Compact icons control sidebar visibility, request/response visibility and split/stack layout. Hover for a label. App settings open as a separate full page. HTTP methods are the supported request kinds; GraphQL, WebSocket and gRPC are outside this milestone.

## Persistence and migration

`projects.json` is a small, versioned catalog with global app display preferences. Project workspaces live in `projects/<stable-id>/workspace.json`, inside the development or release data directory. Catalog and workspace writes are private and atomic. App display preferences persist even when no project is selected. The catalog is written after the referenced workspace snapshots. Background revisions prevent stale writes from replacing newer edits; normal quit waits for all visited projects and catalog changes to save.

A previous workspace is copied into an **Imported workspace** project on first migration, preserving named requests/folders and assigning unfiled requests to a collection. The previous workspace remains untouched. Migration filters only exact untouched development examples; edited user requests are preserved. Fresh release installations have no sample projects or local endpoints. Development examples appear only in the development data space.

Switching projects cancels pending requests and preserves visited projects' live draft credentials, environments and memory-only run history until ACW exits. Secrets are still removed from every disk snapshot; secret environment values clear on restart. No run history is saved. Workspaces use format 7, which allows empty projects, empty collections and zero open tabs.

If the catalog cannot be read, ACW preserves it and disables saving for that session instead of replacing it. Keep the data directory and diagnose the file error before restarting. Collection import/export remains explicit, local, additive and redacted; existing destinations are never overwritten.

`make test-native` exercises creation, isolation, drag/drop controllers, undo, closed tabs, global preferences and restart/redaction in a disposable directory. It verifies controller state and persistence, not actual mouse gestures or pixel layout.

## Remove and restore

Use a project’s `···` menu → **Move to Trash…**, or workspace Actions → **Project actions…**. Confirmation shows the collection/request counts. An active project closes safely and preserves its latest snapshot. A project still loading cannot reopen itself after removal. Other projects remain untouched.

The picker’s **Trash** view lists removed projects with **Restore**. Project IDs, collections and saved drafts survive restoration and restart. Trash is a catalog state: workspace files remain at their stable local paths. ACW does not permanently erase project files or offer Empty Trash in this milestone. Trashed projects count toward the 1000-project catalog limit. A catalog containing only trashed projects never reseeds development examples or remigrates an old workspace. Secrets remain redacted on disk.

Requests, folders and collections use **Delete…** in their context menus; request tabs also offer Delete. Their confirmation is separate from **Close tab**, which keeps the request. Deleting a collection/folder removes its nested requests and cancels their pending work. Undo restores them for the current session (last 20 organization changes); unlike project Trash, this Undo does not survive quitting.

`make test-native` covers cancel/confirm/undo, active/inactive project isolation, restart restoration with stable IDs, secret redaction, and removal while a background project load is pending. Fixtures use disposable data folders.

## Shared authentication settings

Use a project row menu → **Project settings…**, or workspace Actions → **Project actions… → Project settings…**. A collection/folder menu → **Collection settings…** opens the enclosing collection’s settings. These are separate from app-wide Settings. Save applies the editor transaction; Cancel leaves the active policy unchanged.

New requests default to **Inherit**. Resolution is explicit request auth → collection auth → project auth. Nested folders use their enclosing collection’s policy. A collection’s **Inherit** uses the project policy; **No auth** at either request or collection level stops inheritance. Explicitly entered headers/query parameters still apply. The request Auth tab shows the inherited source/type, with a link to manage shared auth. Send and cURL use the same environment resolution.

Moving an inheriting request changes its effective collection policy. Duplicating a collection copies its explicit policy; deleting and undoing a collection recovers it. Project switching keeps policies isolated, including runtime secrets. Older workspaces keep explicit request choices rather than silently inheriting. Only auth metadata and whole variable references survive restart; literal passwords/tokens/key values and secret variable values do not. Local collection export freezes inherited choices per request; imports never silently pick up the destination project’s auth.
