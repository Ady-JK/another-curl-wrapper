#!/usr/bin/env python3
"""Redirect UI/controller and restart checks. Servers and storage are local and disposable."""
import json
import os
from pathlib import Path
import socket
import subprocess
import tempfile
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlparse

binary = Path(__file__).resolve().parents[1] / 'target/debug' / ('acw.exe' if os.name == 'nt' else 'acw')
seen = []
class Fixture(BaseHTTPRequestHandler):
    def do_GET(self): self.respond()
    def do_POST(self): self.respond()
    def respond(self):
        path = urlparse(self.path).path
        body = self.rfile.read(int(self.headers.get('Content-Length', '0')))
        seen.append((self.command, path, body))
        if path == '/drop':
            self.connection.shutdown(socket.SHUT_RDWR); self.connection.close(); return
        if path == '/slow': time.sleep(2)
        location = None
        code = 200
        if path.startswith('/redirect/'):
            n = int(path.rsplit('/', 1)[1])
            if n: code, location = 302, f'/redirect/{n-1}'
        elif path == '/loop': code, location = 302, '/loop'
        elif path == '/blocked': code, location = 302, 'file:///unused-fixture'
        elif path == '/missing': code = 302
        elif path == '/to-drop': code, location = 302, '/drop'
        elif path == '/to-slow': code, location = 302, '/slow'
        elif path == '/post302': code, location = 302, '/final'
        elif path == '/post307': code, location = 307, '/final'
        payload = b'ok' if code == 200 else b''
        self.send_response(code)
        if location: self.send_header('Location', location)
        self.send_header('Content-Length', str(len(payload)))
        self.end_headers()
        try: self.wfile.write(payload)
        except (BrokenPipeError, ConnectionResetError): pass
    def log_message(self, *args): pass

def run(root, script, *markers):
    result = subprocess.run([str(binary)], env=dict(os.environ, ACW_DATA_DIR=str(root), ACW_DEBUG_SCRIPT=script), capture_output=True, text=True, timeout=45)
    if result.returncode or any(m not in result.stderr for m in markers):
        print(result.stderr[-6000:]); raise SystemExit('Native redirect workflow failed')
    print('\n'.join(line for line in result.stderr.splitlines() if line.startswith('ACW_')))

server = ThreadingHTTPServer(('127.0.0.1', 0), Fixture)
worker = threading.Thread(target=server.serve_forever, daemon=True); worker.start()
base = f'http://127.0.0.1:{server.server_port}'
try:
    with tempfile.TemporaryDirectory(prefix='acw-redirect-flow-') as directory:
        root = Path(directory)
        run(root, f'wait:250;pcreate:Redirects;wait:350;flowprepare:{base}/redirect/3;wait:100;send;wait:500;flowassert:paused,0;flowtogglecheck;hop;wait:600;flowassert:complete,3;wait:150;flowinspect;wait:200;flowinspectcheck;bodyview:raw;wait:180;flowinspectcheck;bodyview:pretty;wait:180;flowinspectcheck;rtab:redirects;wait:150;send;wait:600;flowassert:complete,3;wait:150;quit', 'ACW_REDIRECT_FLOW_paused_0_OK', 'ACW_REDIRECT_TOGGLE_NO_SEND_OK', 'ACW_REDIRECT_INSPECT_NO_SEND_OK', 'ACW_REDIRECT_FLOW_complete_3_OK')
        assert [p for _, p, _ in seen] == [f'/redirect/{n}' for n in [3,2,1,0,3,2,1,0]]
        catalog = json.loads((root / 'projects.json').read_text())
        workspace = root / 'projects' / catalog['projects'][0]['id'] / 'workspace.json'
        saved = json.loads(workspace.read_text())
        assert saved['requests'][0]['follow_redirects']
        assert all('flow' not in key and 'history' not in key for key in saved)
        run(root, 'wait:250;pselect:0;wait:450;flowrestore;quit', 'ACW_REDIRECT_PREFERENCE_ONLY_RESTART_OK')
    with tempfile.TemporaryDirectory(prefix='acw-redirect-stops-') as directory:
        root = Path(directory)
        steps = 'wait:250;pcreate:Stops;wait:350;'
        for path, state, hops in [('/loop','limit',10),('/blocked','blocked',0),('/missing','blocked',0),('/to-drop','failed',1),('/final','complete',0)]:
            steps += f'flowprepare:{base}{path};wait:80;togglefollow;send;wait:650;flowassert:{state},{hops};wait:150;'
        steps += f'flowprepare:{base}/to-slow;wait:80;togglefollow;send;wait:250;flowcancel;wait:2400;flowassert:canceled,0;wait:150;quit'
        run(root, steps, 'ACW_REDIRECT_FLOW_limit_10_OK', 'ACW_REDIRECT_FLOW_blocked_0_OK', 'ACW_REDIRECT_FLOW_failed_1_OK', 'ACW_REDIRECT_FLOW_canceled_0_OK')
    with tempfile.TemporaryDirectory(prefix='acw-redirect-budget-') as directory:
        root = Path(directory)
        run(root, f'wait:250;pcreate:Budget;wait:350;historybudget:1;flowprepare:{base}/redirect/3;wait:80;togglefollow;send;wait:600;flowassert:complete,3;asserthistory:1;quit', 'ACW_REDIRECT_FLOW_complete_3_OK', 'ACW_HISTORY_BUDGET_CHECK_OK')
    start = len(seen)
    with tempfile.TemporaryDirectory(prefix='acw-redirect-method-') as directory:
        root = Path(directory)
        run(root, f'wait:250;pcreate:Methods;wait:350;flowprepare:{base}/post302;wait:80;flowpost;togglefollow;send;wait:500;flowassert:complete,1;flowprepare:{base}/post307;wait:80;flowpost;togglefollow;send;wait:500;flowassert:complete,1;wait:150;quit', 'ACW_REDIRECT_FLOW_complete_1_OK')
        methods = [(method, path, body) for method, path, body in seen[start:] if path in ['/post302','/post307','/final']]
        assert methods == [('POST','/post302',b'fixture-body'),('GET','/final',b''),('POST','/post307',b'fixture-body'),('POST','/final',b'fixture-body')]
    print('ACW_NATIVE_REDIRECT_FLOW_ROUNDTRIP_OK')
finally:
    server.shutdown(); server.server_close(); worker.join(timeout=3)
