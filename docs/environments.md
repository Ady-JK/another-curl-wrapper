# Environments

Open the environment selector in the title bar or "Manage environments" in the
command palette. Create an environment, name it, add variables, then Save changes
(⌘↵). Arrows choose an existing environment; None disables substitution. Cancel
or Esc discards edits. Switching within the editor preserves pending edits until
Save or Cancel. Variable rows can be removed with the minus control.

Use `{{base_url}}` in the URL, `{{name}}` in a header/body, or
`{{access_token}}` in the Auth tab. Send and cURL view/copy use the same resolved
request. The saved request retains the template. Nested references work;
`\{{name}}` produces literal braces. Substitution is textual: encode query
values and escape JSON strings as appropriate for the request you want to send.

Names start with an ASCII letter or underscore and may then contain letters,
digits, dots, hyphens and underscores. Duplicate names, missing values, cycles,
oversized values and excessive expansion are reported before sending. The
resolver rejects invalid headers, including injected line breaks.

Secret values are masked and cannot be copied from their fields. Mark custom
secrets explicitly; names recognized by ACW's secret rules are always secret.
Definitions persist, but secret values are removed by Store before writing and
must be entered again after restarting. A referenced secret with no value blocks
sending. Safe references in secret query/body fields and header values survive
redaction; complete references in Auth fields save only the variable name.
Literal credentials and mixed literal/reference credentials are not saved.

Limits: 32 environments in the editor, 256 variables per environment, 64 KiB per
value, 32 reference levels, 4,096 substitutions and 1 MiB of expanded text per
field. Ordinary text without references retains its existing size behavior.

Workspace format 2 adds environments and auth variable references. Format 1
loads with no environment selected. Older ACW builds preserve newer-format
workspaces as backups instead of overwriting them.
Format 3 additionally stores the response limit; formats 1 and 2 default to 256 MiB.
