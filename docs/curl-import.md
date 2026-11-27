# cURL import

The library importer parses one POSIX `curl` command into a request and redirect
settings. It never invokes a shell, reads files, changes proxy configuration or
sends a request. Open the native dialog with ⌘⇧I or the "Import cURL" command.
Paste the command, review its URL/method/header count/body size/settings, then
choose Import request (⌘↵). Import never sends. Cancel/Esc clears the command.
Preview parsing is debounced and runs off the UI thread.

Supported: HTTP/HTTPS URL, `--url`, `-X`/`--request`, repeated `-H`/`--header`,
literal `-d`/`--data`/`--data-ascii`, `--data-raw`, literal `--data-binary`,
`--json`, `-u`/`--user user:password`, literal `-b`/`--cookie name=value`,
`-A`/`--user-agent`, `-e`/`--referer`, `-m`/`--max-time` (0.1–300 seconds),
`-k`/`--insecure`, `-L`/`--location`, `-I`/`--head`, `-G`/`--get` and
`-s`/`-S`, plus `--compressed` (negotiates gzip/Brotli unless an explicit
Accept-Encoding header is present). Short options can be grouped or carry an attached value; long value
options accept `--name=value`. Quoting and escaped line continuations work.

Repeated form data is joined with `&`; repeated JSON data is concatenated.
JSON supplies default Accept and Content-Type headers, and other data supplies
the cURL form Content-Type default. Explicit headers win. Basic auth supplies
Authorization only when an explicit Authorization header is absent.

Unknown flags, multiple URLs, URL globbing, file/stdin input,
shell expansion/operators and malformed input are rejected. Errors do
not echo pasted arguments, which may contain credentials. Single-quoted shell
expansion syntax is ordinary literal text. Imports are limited to 1 MiB.

Imported requests must pass through the same secret-redacting workspace store
as manually authored requests. The pasted command itself must never be saved.
