#!/usr/bin/env python3
"""Disposable native controller/restart E2E; requires a graphical desktop.

No synthetic keyboard/mouse events, external hosts, or user workspace access.
"""
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path
import json
import os
import subprocess
import tempfile
import threading
import time
import uuid

BINARY = Path(__file__).resolve().parents[1] / "target/debug" / (
    "acw.exe" if os.name == "nt" else "acw"
)


def run(root, script, *markers):
    env = dict(os.environ, ACW_DATA_DIR=str(root), ACW_DEBUG_SCRIPT=script)
    result = subprocess.run(
        [str(BINARY)], env=env, capture_output=True, text=True, timeout=40
    )
    if result.returncode or any(marker not in result.stderr for marker in markers):
        print(result.stderr[-7000:])
        raise SystemExit("Native project workflow failed")
    print("\n".join(s for s in result.stderr.splitlines() if s.startswith("ACW_")))


with tempfile.TemporaryDirectory(prefix="acw-project-e2e-") as folder:
    root = Path(folder)
    run(
        root,
        "wait:300;ppicker;pcreate:Alpha;wait:450;pempty;pseed;wait:350;"
        "pcreate:Beta;wait:450;pempty;pselect:0;wait:450;pmemory;"
        "pleave;wait:300;ppicker;uiseed;quit",
        "ACW_PROJECT_EDIT_DRAG_UNDO_ZERO_TABS_OK",
        "ACW_PROJECT_MEMORY_ISOLATION_OK",
    )
    catalog = json.loads((root / "projects.json").read_text())
    assert [p["name"] for p in catalog["projects"]] == ["Alpha", "Beta"]
    assert [p["requests"] for p in catalog["projects"]] == [2, 0]
    for path in root.rglob("*.json"):
        text = path.read_text()
        assert "fixture-secret-never-persist" not in text
        assert "fixture-environment-secret" not in text
    run(
        root,
        "wait:300;ppicker;uirestore;pselect:0;wait:450;prestore;uirestore;quit",
        "ACW_PROJECT_RESTART_REDACTION_OK",
    )
    run(
        root, "wait:300;ppicker;pselect:1;wait:450;pempty;quit",
        "ACW_PROJECT_ISOLATION_OK",
    )
    print("ACW_NATIVE_PROJECT_DISK_ROUNDTRIP_OK")

with tempfile.TemporaryDirectory(prefix="acw-migration-e2e-") as folder:
    root = Path(folder)
    original = json.dumps({
        "version": 5, "folders": [], "open_tabs": [0], "active": 0,
        "request_height": 300, "show_compare": True,
        "requests": [{"stable_id": uuid.uuid4().hex, "name": "Existing request",
                      "method": "GET", "url": "http://127.0.0.1/custom",
                      "headers": [], "body": ""},
                     {"stable_id": uuid.uuid4().hex, "name": "", "method": "GET",
                      "url": "http://127.0.0.1:8080/ok", "body": "",
                      "headers": [{"enabled": True, "key": "Accept", "value": "application/json"}]}],
    })
    (root / "workspace.json").write_text(original)
    run(root, "wait:300;ppicker;pselect:0;wait:450;pmigrated;quit",
        "ACW_PROJECT_MIGRATION_OK")
    assert (root / "workspace.json").read_text() == original
    print("ACW_PROJECT_ORIGINAL_PRESERVED_OK")

with tempfile.TemporaryDirectory(prefix="acw-catalog-error-e2e-") as folder:
    root = Path(folder)
    original = '{"version":99,"projects":[]}'
    (root / "projects.json").write_text(original)
    run(root, "wait:300;ppicker;pcreate:Transient;wait:450;pempty;quit",
        "ACW_PROJECT_ISOLATION_OK")
    assert (root / "projects.json").read_text() == original
    print("ACW_PROJECT_CATALOG_ERROR_PRESERVED_OK")


class SlowFixture(BaseHTTPRequestHandler):
    received = threading.Event()

    def do_GET(self):
        self.received.set()
        time.sleep(1.5)
        try:
            self.send_response(200)
            self.end_headers()
            self.wfile.write(b"local cancellation fixture")
        except (BrokenPipeError, ConnectionResetError):
            pass

    def log_message(self, *args):
        pass


server = HTTPServer(("127.0.0.1", 0), SlowFixture)
thread = threading.Thread(target=server.serve_forever, daemon=True)
thread.start()
try:
    with tempfile.TemporaryDirectory(prefix="acw-project-cancel-e2e-") as folder:
        root = Path(folder)
        run(
            root,
            "wait:300;pcreate:Pending;wait:450;"
            f"pcancelstart:http://127.0.0.1:{server.server_port}/delay;wait:250;"
            "pleave;pcreate:Other;wait:450;pempty;wait:1700;"
            "pselect:0;wait:450;pcancelassert;quit",
            "ACW_PROJECT_SWITCH_CANCEL_OK",
        )
        assert SlowFixture.received.is_set()
finally:
    server.shutdown()
    server.server_close()
    thread.join(timeout=3)
