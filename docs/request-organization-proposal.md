# Request organization proposal

Approved by the owner on November 26, 2026: docs/mockups/request-organization.svg.

The next milestone adds persistent request names and nested folders. Sidebar,
tabs, palette and search use the same name, with URL-derived labels as the
fallback for existing requests. Context-menu/palette actions handle rename,
duplicate, move, new folder and remove with Undo. Keep the current editor tabs
and transport behavior. Migrate old workspaces without dropping requests.

Portable local collections use a versioned JSON manifest plus one JSON file per
request with stable identifiers, so renaming a request does not rename every
related file. Preserve variable references; use workspace-equivalent redaction
for credentials and secret variable values. Import/export always selects an
explicit local source/destination and never sends requests. Export must refuse
unrelated existing files. Reject traversal, symlinks and inconsistent manifests.

This proposal covers explicit folder import/export. Live filesystem watching,
remote synchronization, Git operations and additional foreign-format importers
remain separate milestones. Keep ordinary workspace autosave as it works today.
