#!/usr/bin/env python3
"""Disposable native body-authoring/save/restart checks against loopback only."""
import json
import os
from pathlib import Path
import subprocess
import tempfile
import threading
from email.parser import BytesParser
from email.policy import default
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

root = Path(__file__).resolve().parents[1]
binary = root / 'target/debug' / ('acw.exe' if os.name == 'nt' else 'acw')
seen = []
class Fixture(BaseHTTPRequestHandler):
    def do_POST(self):
        data = self.rfile.read(int(self.headers.get('Content-Length', '0')))
        seen.append((self.headers.get('Content-Type', ''), data))
        payload = b'{"ok":true}'
        self.send_response(200)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)
    def log_message(self, *args):
        pass

def run(directory, file, url, script, *markers):
    result = subprocess.run([str(binary)], env=dict(os.environ,
        ACW_DATA_DIR=str(directory), ACW_BODY_FILE=str(file), ACW_BODY_URL=url,
        ACW_DEBUG_SCRIPT=script), capture_output=True, text=True, timeout=100)
    if result.returncode or any(m not in result.stderr for m in markers):
        print(result.stderr[-9000:])
        raise SystemExit('Native body workflow failed')
    print('\n'.join(line for line in result.stderr.splitlines() if line.startswith('ACW_BODY_')))

server = ThreadingHTTPServer(('127.0.0.1', 0), Fixture)
worker = threading.Thread(target=server.serve_forever, daemon=True)
worker.start()
try:
    with tempfile.TemporaryDirectory(prefix='acw-native-bodies-') as folder:
        directory = Path(folder)
        file = directory / 'selected-file.bin'
        payload = bytes(range(256)) * 4096
        file.write_bytes(payload)
        url = f'http://127.0.0.1:{server.server_port}/upload'
        script = ('wait:200;pcreate:Body authoring;wait:300;bodytest:setup;'
            'bodytest:json;wait:350;bodytest:jsoncheck;send;await:body;'
            'bodytest:form;wait:120;send;await:body;'
            'bodytest:multipart;wait:350;bodytest:filecheck;send;await:body;'
            'bodytest:binary;wait:350;bodytest:filecheck;send;await:body;'
            'bodytest:preserved;bodytest:duplicate;wait:150;bodytest:scroll;wait:150;bodytest:scrollcheck;'
            'bodytest:completion;wait:150;bodytest:completioncheck;'
            'theme:light;bodytest:json;wait:350;bodytest:jsoncheck;'
            'bodytest:stale;wait:350;bodytest:stalecheck;'
            'bodytest:suspend;wait:350;bodytest:suspendcheck;wait:350;bodytest:deletepending;wait:350;bodytest:choicecancel;wait:350;bodytest:save;wait:250;quit')
        run(directory, file, url, script, 'ACW_BODY_JSON_ASSIST_OK',
            'ACW_BODY_FILE_SELECTED_WITHOUT_READING_CONTENT_OK',
            'ACW_BODY_DRAFT_PRESERVATION_OK', 'ACW_BODY_VIRTUAL_FORM_SCROLL_OK',
            'ACW_BODY_COMPLETION_OK', 'ACW_BODY_STALE_SELECTION_REJECTED_OK',
            'ACW_BODY_DUPLICATE_UNDO_OK', 'ACW_BODY_SUSPEND_CANCELS_PENDING_OK', 'ACW_BODY_DELETE_PENDING_UNDO_OK', 'ACW_BODY_CANCELED_CHOICE_KEEPS_READY_FILE_OK', 'ACW_BODY_SAVE_READY')
        assert len(seen) == 4, 'Authoring, selecting and copying must not send requests'
        assert seen[0] == ('application/json', b'{"number":129.00,"name":"local","active":true}')
        assert seen[1] == ('application/x-www-form-urlencoded', b'tag=a%2Bb+%26+caf%C3%A9&tag=')
        content_type, multipart = seen[2]
        message = BytesParser(policy=default).parsebytes(
            f'Content-Type: {content_type}\r\nMIME-Version: 1.0\r\n\r\n'.encode() + multipart)
        parts = list(message.iter_parts())
        assert len(parts) == 2
        assert parts[0].get_payload(decode=True) == b'@literal;type=text/plain'
        assert parts[1].get_payload(decode=True) == payload
        assert seen[3] == ('application/octet-stream', payload)
        catalog = json.loads((directory / 'projects.json').read_text())
        workspace = directory / 'projects' / catalog['projects'][0]['id'] / 'workspace.json'
        saved = workspace.read_text()
        assert str(file) not in saved and 'selected-file.bin' not in saved
        assert 'literal-private-form-value' not in saved
        assert json.loads(saved)['version'] == 8
        run(directory, file, url,
            'wait:200;pselect:0;wait:400;bodytest:restore;quit',
            'ACW_BODY_RESTART_REDACTION_AND_RESELECT_OK')
        assert len(seen) == 4
    print('ACW_BODY_NATIVE_WORKFLOW_OK')
finally:
    server.shutdown()
    server.server_close()
    worker.join(timeout=3)
