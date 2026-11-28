# Desktop platforms

ACW keeps Rust and GPUI 0.2.2. The manifest selects native Metal with runtime shaders plus font-kit on macOS, X11/Wayland on Linux, and the Windows backend/manifest on Windows. The default `desktop` feature builds the native app; `--no-default-features` builds the transport/storage library without a display server.

## Build on the destination OS

- macOS: `make build` produces `dist/ACW.app`, with a local ad-hoc signature. `make verify-build` checks bundle metadata and the release flavor. Distribution signing/notarization requires the owner's Apple identity and is a separate release step.
- Linux: `make build` produces `dist/ACW-Linux-<version>/bin/acw` and an optional desktop entry. It requires the system development libraries used by GPUI's X11/Wayland, Vulkan, font and text stacks, including DejaVu Sans Mono for the request/response editors. Provision those through the organization's approved OS repositories. This is a native dynamically linked build, not a universal Linux binary; build against the oldest distribution you intend to support.
- Windows: run `make build` in a configured MSVC Rust environment using Git Bash (GNU Make/awk) with PowerShell available. It produces a portable `dist/ACW-Windows-<version>/acw.exe`. Windows signing and installer distribution are separate release steps.

Packaging refuses to overwrite existing Linux/Windows output directories. Choose a new destination or move the previous package aside. No target downloads, registry changes, global installs, pushes or cloud build jobs are performed by these commands.

Use `make check-core` and `make test-core` for local headless checks. Use `make check`, `make test`, `make build`, then exercise the native UI on **each destination OS** before publishing. `make run` includes the isolated development examples and Test lab; `make build` excludes them.

## OS integration

ACW draws its red Close, yellow Minimize and green Maximize/Restore circles in every header (Projects, workspace and Settings). Startup requests a maximized window, keeping desktop panels accessible; green restores a window sized for the display. Drag empty header space to move it, or double-click that space to maximize/restore. The system still performs the move/resize operations: Linux explicitly wires client-side edge/corner resize targets and cursors, macOS retains AppKit resizing while hiding only the system buttons, and Windows retains native frame hit testing. Header buttons do not start drags. On macOS startup selects the display under the pointer; Linux output placement is delegated to the compositor. A Linux compositor can insist on server decorations, in which case its outer frame remains available as a fallback.

Run `python3 scripts/test-native-window.py` after `make build-dev` for disposable native maximize/restore/resize checks (also minimize/restore on macOS) and save-on-close verification. This calls the control operations directly; it does not claim mouse dragging or Linux/Windows desktop validation.

User data uses `~/Library/Application Support/ACW` on macOS, `%LOCALAPPDATA%/ACW` on Windows (falling back to the user's AppData/Local), and `$XDG_DATA_HOME/acw` or `~/.local/share/acw` on Linux. Development and release data remain separate. `ACW_DATA_DIR` provides an explicit test directory. Command shortcuts use Command on macOS and Control elsewhere; text fields use the platform's word-navigation keys. Editors prefer Menlo on macOS, Consolas on Windows and DejaVu Sans Mono on Linux. Native dialogs, clipboard and trust-store verification remain provided by GPUI and rustls-platform-verifier.

Unix creates private directories/files with 0700/0600 permissions. Windows protects new data files with an owner/SYSTEM DACL before content is written; operations fail if protection cannot be applied. Collection reads remain capability-relative on all platforms, reject symlinks and hardlinks, and enforce the existing bounded inventories and sizes.

## Validation status

The implementation was developed on an Apple Silicon Mac. macOS compilation, local integration tests and scripted native controller workflows can be verified here. The existing cached Linux containers have no Rust compiler; no toolchains or images were downloaded. Windows and Linux desktop builds, rendering, native dialogs, DACL behavior and real mouse dragging **remain unverified** until destination machines are available. Source portability is not a claim of release certification on those systems.
