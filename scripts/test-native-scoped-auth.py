#!/usr/bin/env python3
"""Disposable native auth editor and real loopback Send workflow; no external hosts."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

binary = Path(__file__).resolve().parents[1] / 'target/debug' / ('acw.exe' if os.name == 'nt' else 'acw')
seen = []
class Fixture(BaseHTTPRequestHandler):
    def do_GET(self):
        seen.append(self.headers.get('Authorization', ''))
        self.send_response(200)
        self.send_header('Content-Length', '2')
        self.end_headers()
        self.wfile.write(b'ok')
    def log_message(self, *args): pass

def run(root, script, *markers):
    result = subprocess.run([str(binary)], env=dict(os.environ, ACW_DATA_DIR=str(root), ACW_DEBUG_SCRIPT=script), capture_output=True, text=True, timeout=40)
    if result.returncode or any(m not in result.stderr for m in markers):
        print(result.stderr[-6000:]); raise SystemExit('Native scoped auth workflow failed')
    print('\n'.join(line for line in result.stderr.splitlines() if line.startswith('ACW_')))

server = ThreadingHTTPServer(('127.0.0.1', 0), Fixture)
worker = threading.Thread(target=server.serve_forever, daemon=True)
worker.start()
try:
    with tempfile.TemporaryDirectory(prefix='acw-scoped-auth-') as directory:
        root = Path(directory)
        run(root, f'wait:250;pcreate:Scoped auth;wait:350;scopeseed:http://127.0.0.1:{server.server_port}/auth;wait:180;scopeeditshow;wait:150;scopekind:basic;wait:150;scopereveal;wait:100;scopekind:apikey;wait:150;scopekind:none;wait:150;scopekind:inherit;wait:150;scopecancelcheck;wait:100;scopemovecheck;send;wait:400;scopeproject;send;wait:400;scopeoverride;send;wait:400;scopenone;scopeassert:;send;wait:400;scopeinherit;scopeassert:Bearer fixture-project-token;pcreate:Other;wait:350;scopeemptycheck;pselect:0;wait:350;scopememory;pleave;scopepicker;wait:400;scopepickercheck;wait:100;quit', 'ACW_SCOPE_ALL_EDITOR_FORMS_CANCEL_OK', 'ACW_SCOPE_MOVE_AND_LATER_AUTH_EDIT_UNDO_OK', 'ACW_SCOPE_TRANSACTIONS_DUPLICATE_DELETE_UNDO_OK', 'ACW_SCOPE_OTHER_PROJECT_EMPTY_OK', 'ACW_SCOPE_PROJECT_MEMORY_ISOLATION_OK', 'ACW_SCOPE_PICKER_SETTINGS_OK')
        assert seen == ['Bearer fixture-collection-token', 'Bearer fixture-project-token', 'Basic Zml4dHVyZTpwYXNzd29yZA==', '']
        catalog = json.loads((root / 'projects.json').read_text())
        workspace = root / 'projects' / catalog['projects'][0]['id'] / 'workspace.json'
        saved_text = workspace.read_text()
        for secret in ['fixture-project-token', 'fixture-collection-token', 'fixture-discard', 'password']:
            # 'password_variable' is a safe field name, not a literal password.
            assert f'"{secret}"' not in saved_text
        saved = json.loads(saved_text)
        assert saved['requests'][0]['auth_inherit']
        assert saved['shared_auth']['project']['kind'] == 'bearer'
        run(root, 'wait:250;pselect:0;wait:400;scoperestore;quit', 'ACW_SCOPE_RESTART_SHAPES_NO_SECRETS_OK')
    print('ACW_NATIVE_SCOPED_AUTH_ROUNDTRIP_OK')
finally:
    server.shutdown(); server.server_close(); worker.join(timeout=3)
