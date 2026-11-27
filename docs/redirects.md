# Redirect flows and automatic following

Open **Flow** beside **Connection**, or click the redirect count beside the HTTP version in the response header. Completed chains no longer use a separate banner. The route shows the actual starting URL, each recorded request’s method/status and measured duration, and the final-response URL when following completes. The request editor keeps its original URL/template.

Enable **Auto-follow redirects** in the request **Settings** tab (previously Options). It remains a saved per-request preference; the response toolbar and Flow page contain no Auto-follow switches. Changing the switch alone never sends traffic. Choose **Send** to start a fresh chain, or **Follow**/**Follow remaining** to continue the displayed chain automatically. With Auto-follow off, **Follow next** performs one hop. Automatic following stops at ten redirects, counting an already-followed manual prefix. At the limit, an explicit manual Follow can request one additional hop; it does not reset the automatic budget.

The route marks paused, blocked, failed, canceled and limit-reached chains explicitly. A destination requested without a response is shown as a failed/canceled attempt, never as a successful final response. For cancellation, the next attempt has no invented status or timing. The timeline and response header describe the selected individual request; the route’s **summed request time** adds recorded network durations and excludes time between manual follows, UI work and body presentation/decoding.

Click any hop row to select its detail panel. The numbered rail connects hops with downward arrows; elapsed times and relative duration bars stay at the right edge. The separate Start/Final summary is removed; the first and last rows show those URLs. Selection does not send a request. The panel shows the full retained URL, total time, connection/protocol and DNS/TCP/TLS/waiting/download measurements or their actual skip reasons. Expired response bodies keep their timing metadata; the panel says **Response details expired**. Use **Open response** when available to inspect an existing response without resending. Returning to Flow preserves its route, selection and scroll position, including after Raw/Pretty changes. Close the detail panel with its close icon; drag its divider to resize, or double-click to reset. Inspector size saves globally.

Each new Send starts a separate route. Following an older response creates a branch from that response, without mixing in later runs. Project histories and flows stay isolated. Flow details are memory-only and clear on restart; only the Auto-follow preference is saved.

## Rules and limits

- Existing rules apply to automatic and manual following: 301/302 after POST and 303 become GET; 307/308 preserve the method and body. Body headers are removed when the method changes, and the old Host header is removed.
- Cross-origin redirects strip Authorization, Cookie and Proxy-Authorization headers. The flow identifies origin changes and HTTPS-to-HTTP transitions. Other header/query data follows the existing request rules.
- Missing/invalid Location headers and unsupported schemes stop with a reason. Only HTTP/HTTPS are followed.
- History retains at most 50 runs with its existing 64 MiB body budget. Each retained run keeps lightweight route metadata even if earlier hop bodies are evicted; an in-flight redirect captures its prefix before another request can evict it.
- Route metadata retains at most 64 steps and 128 KiB of URL text per route, preserving the starting and latest entries. Individual URL displays stop at 16 KiB on a UTF-8 boundary. Any omitted entries or truncated URLs are labeled explicitly; original request/response limits are unchanged.

`make test-native` includes loopback-only checks for manual/automatic following, exact request counts during inspection, method/body rules, failed/blocked targets, cancellation with late results, large-response eviction and preference-only restart. Native visual appearance and physical pointer interaction remain manual checks.

## Scrolling

The hop list uses GPUI’s pixel-scrolled `uniform_list` and a persistent scroll handle for the displayed route. Only visible rows are built. Row heights stay uniform through selection and font changes; short URL previews and labels are prepared once per route. Scrolling does not parse URLs, format every hop or construct offscreen detail panels. The selected inspector is a sibling of the list, and its full URL scrollers are absent from the hop rows. Selecting a hop preserves the route cache.

The native Flow UI fixture contains 64 metadata rows, not a network load test. It checks the visible render range, scrolling to the last row, one-time preparation, short/long URL geometry at different window sizes, large fonts/light mode, expired/retained hop inspection and cache isolation across projects. These verify the rendering mechanism, not physical trackpad feel or a frame-rate guarantee.
