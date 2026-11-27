#!/usr/bin/env python3
"""Native chrome/controller and restart checks using isolated temporary storage."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, HTTPServer

binary = Path(__file__).resolve().parents[1] / 'target/debug' / ('acw.exe' if os.name == 'nt' else 'acw')
def run(root, script, *markers):
    result = subprocess.run([str(binary)], env=dict(os.environ, ACW_DATA_DIR=str(root), ACW_DEBUG_SCRIPT=script), capture_output=True, text=True, timeout=40)
    if result.returncode or any(m not in result.stderr for m in markers):
        print(result.stderr[-5000:]); raise SystemExit('Native chrome workflow failed')
    print('\n'.join(line for line in result.stderr.splitlines() if line.startswith('ACW_')))

class SlowFixture(BaseHTTPRequestHandler):
    def do_GET(self):
        time.sleep(1)
        self.send_response(200)
        self.send_header('Content-Length', '2')
        self.end_headers()
        self.wfile.write(b'ok')
    def log_message(self, *args): pass

server = HTTPServer(('127.0.0.1', 0), SlowFixture)
worker = threading.Thread(target=server.serve_forever, daemon=True)
worker.start()
with tempfile.TemporaryDirectory(prefix='acw-chrome-') as directory:
    root = Path(directory)
    run(root, f'wait:250;chromecheck;wait:180;dialogshow;wait:200;closeoverlay;wait:150;pcreate:Chrome;wait:450;chromecheck;wait:200;motioncheck;wait:200;motionassert;comfortsend:http://127.0.0.1:{server.server_port}/fixture;wait:150;motionduring;wait:1400;motioncomplete;quit', 'ACW_FULL_PAGE_SETTINGS_RETURN_AND_EMPTY_FORM_OK', 'ACW_REDUCED_MOTION_SOLID_CHROME_OK', 'ACW_REDUCED_MOTION_REQUEST_IN_FLIGHT_OK', 'ACW_REDUCED_MOTION_REQUEST_COMPLETED_OK')
    data = json.loads((root / 'projects.json').read_text())
    assert len(data['projects']) == 1
    assert data['preferences']['appearance']['reduced_motion']
    assert not data['preferences']['appearance']['transparency']
    run(root, 'wait:250;motionrestore;pselect:0;wait:450;chromecheck;wait:150;quit', 'ACW_MOTION_RESTART_OK', 'ACW_FULL_PAGE_SETTINGS_RETURN_AND_EMPTY_FORM_OK')
    print('ACW_NATIVE_CHROME_ROUNDTRIP_OK')

server.shutdown(); server.server_close(); worker.join(timeout=3)
