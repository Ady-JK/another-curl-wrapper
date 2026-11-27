# Local collections

Use the Requests `···` menu or the command palette to import/export. A folder’s
`···` menu exports just that folder. Choose a collection folder to see a preview,
then select **Import without sending** (or ⌘↵). Closing discards the preview.
Imports can be undone from the menu/palette or ⌘Z outside text fields.

ACW collections contain `collection.json` and a `requests/` directory with one
`<stable-id>.json` file per request. Format version 1 is explicit in the manifest
and each request file. Names are data, never paths; renaming does not rename files.
Folder export includes its descendants. Workspace export includes every request.
Environment definitions and variable references travel with either export.

Exports use workspace-equivalent redaction: literal credentials, known secret
headers/query/body values and secret environment values are stripped. Re-enter
secrets after importing. Responses, captures, history and proxy configuration are
never included. User-authored names and ordinary values are retained; review
collection contents before sharing them.

Export creates a **new** directory (0700; files 0600). Existing destinations are
refused, including empty folders. The manifest is written last. An interrupted
export may leave an incomplete folder; choose a new destination to retry.

Imports validate the full collection before applying it. Duplicate or malformed
IDs, missing/unlisted files, unsupported versions, dangling folder references,
cycles, symlinks, hard-linked files and non-regular files are rejected. Limits are
1000 requests, 1000 folders, 100 environments, 16 folder levels, 4 MiB for the
manifest, 8 MiB per request and 64 MiB total. No collection scripts are executed.

Imports add a new top-level folder. Existing requests and environment selection
stay in place. Colliding IDs are remapped; colliding environment names receive a
numeric suffix. Imported environment definitions do not replace existing ones;
select the imported environment before sending a templated request. A collection
whose extra containing folder would exceed 16 levels is rejected before applying.
Collections are explicit snapshots, without filesystem watching or remote sync.

## Local verification

`make fmt-check`, `make check` and `make test` cover the pure model, persistence,
file validation/redaction and a real loopback export/import/send roundtrip.
After `cargo build --workspace` and `make server`, debug builds can run the native
controller workflow with saving disabled:

```sh
ACW_NO_SAVE=1 ACW_DEBUG_SCRIPT='wait:100;collectionfixture;wait:800;collectionpreview;collectioncancel;wait:100;collectionfixture;wait:800;collectionpreview;collectionapply;wait:100;send;wait:900;collectionresponse;quit' target/debug/acw
```

Native scripted checks also cover folder operations and undo (`orgcheck`), and
in-flight removal (`orgcancelstart;wait:120;orgcancelremove;wait:700;orgcancelassert`).
These exercise controllers and worker I/O, without synthesizing keyboard/mouse
input. Visual layout, actual typing/clicking and picker interaction require manual
verification. Check long names, collapsed-folder search, move destinations, undo,
import cancellation and exporting to a new folder from the native menus.

Inherited authentication is frozen as an explicit request choice during export. Only safe credential variable references and auth metadata travel; literal secrets never do. Imports always use explicit choices, so they do not silently inherit credentials from the destination project. Shared project/collection settings are not part of the portable collection format.
