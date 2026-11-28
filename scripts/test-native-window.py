#!/usr/bin/env python3
"""Native window operations and save-on-close using disposable local data.

Exercises the same operations as the controls, without injecting mouse events.
Actual title-bar dragging and edge resizing still need destination OS validation.
"""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

binary = Path(__file__).resolve().parents[1] / "target/debug" / (
    "acw.exe" if os.name == "nt" else "acw"
)
steps = (
    "wait:650;windowmaximized;windowzoom;wait:500;windowrestored;"
    "windowresize;wait:300;windowresized;windowzoom;wait:500;windowmaximized;"
)
markers = [
    "ACW_WINDOW_MAXIMIZED_APP_CONTROLS_OK",
    "ACW_WINDOW_RESTORED_APP_CONTROLS_OK",
    "ACW_WINDOW_RESIZED_OK",
]
if sys.platform == "darwin":
    steps += "windowminimize;wait:450;windowminimized;wait:450;windowvisible;"
    markers += ["ACW_WINDOW_MINIMIZED_OK", "ACW_WINDOW_DEMINIMIZED_OK"]
steps += "pcreate:Window controls;wait:450;settings;wait:250;chromecheck;wait:150;quit"
with tempfile.TemporaryDirectory(prefix="acw-window-") as folder:
    result = subprocess.run(
        [str(binary)],
        env=dict(os.environ, ACW_DATA_DIR=folder, ACW_DEBUG_SCRIPT=steps),
        capture_output=True, text=True, timeout=40,
    )
    if result.returncode or any(marker not in result.stderr for marker in markers):
        print(result.stderr[-6000:])
        raise SystemExit("Native window workflow failed")
    for line in result.stderr.splitlines():
        if line.startswith("ACW_"):
            print(line)
    catalog = json.loads((Path(folder) / "projects.json").read_text())
    assert [p["name"] for p in catalog["projects"]] == ["Window controls"]
    print("ACW_NATIVE_WINDOW_SAVE_ON_CLOSE_OK")
