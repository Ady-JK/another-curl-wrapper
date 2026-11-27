#!/usr/bin/env python3
"""Local appearance, resize and usability controller checks; disposable data only."""
from http.server import BaseHTTPRequestHandler,HTTPServer
import threading
import json
import os
from pathlib import Path
import subprocess
import tempfile

binary=Path(__file__).resolve().parents[1]/'target/debug'/('acw.exe' if os.name=='nt' else 'acw')
def run(root,script,*markers):
    r=subprocess.run([str(binary)],env=dict(os.environ,ACW_DATA_DIR=str(root),ACW_DEBUG_SCRIPT=script),capture_output=True,text=True,timeout=40)
    if r.returncode or any(m not in r.stderr for m in markers):
        print(r.stderr[-6000:]);raise SystemExit('Native comfort workflow failed')
    print('\n'.join(s for s in r.stderr.splitlines() if s.startswith('ACW_')))
class ResponseFixture(BaseHTTPRequestHandler):
    def do_GET(self):
        body=json.dumps({"text":"A"*5100,"ok":True}).encode()
        self.send_response(200);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
    def log_message(self,*args):pass
server=HTTPServer(('127.0.0.1',0),ResponseFixture)
thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start()
with tempfile.TemporaryDirectory(prefix='acw-comfort-') as directory:
    root=Path(directory)
    run(root,f'wait:250;pcreate:Comfort;wait:450;pseed;wait:200;theme:light;wait:180;themecheck;wait:100;showappearance;wait:150;fontcheck;wait:200;fonttyped;wait:150;fontblur;wait:150;fonttypedcheck;wait:150;themecheck;wait:100;resizecheck;wait:200;theme:system;wait:180;themecheck;wait:100;theme:dark;wait:180;themecheck;wait:100;theme:light;wait:180;themecheck;wait:100;comfortsend:http://127.0.0.1:{server.server_port}/response;wait:900;comfortresponse;bodyfont:22;wait:180;bodyfont:18;wait:180;rtab:headers;wait:150;rtab:body;wait:150;comfortclose;quit','ACW_LIVE_FONTS_PRESERVE_DRAFTS_OK','ACW_REGION_RESIZE_RESET_OK','ACW_LIVE_THEME_OK')
    catalog=json.loads((root/'projects.json').read_text());assert catalog['preferences']['appearance']['theme']=='light'
    for file in root.rglob('*.json'):
        text=file.read_text();assert 'fixture-secret-never-persist' not in text and 'fixture-environment-secret' not in text
    run(root,'wait:300;comfortrestore;showappearance;wait:150;pselect:0;wait:450;prestore;comfortrestore;quit','ACW_APPEARANCE_LAYOUT_RESTART_OK','ACW_PROJECT_RESTART_REDACTION_OK')
    print('ACW_NATIVE_COMFORT_ROUNDTRIP_OK')

with tempfile.TemporaryDirectory(prefix='acw-usability-') as directory:
    root=Path(directory)
    run(root,'wait:250;pcreate:Quality;wait:450;pseed;wait:150;tabcheck;wait:150;formatseed;wait:300;formatcheck;formatstale;wait:300;formatstalecheck;formatinvalid;wait:300;formatinvalidcheck;formatseed;wait:300;formattedget;wait:200;pcreate:Other;wait:450;tabisolation;pselect:0;wait:450;quit','ACW_TAB_CLOSE_REOPEN_REORDER_OK','ACW_JSON_FORMAT_UNDO_NO_SEND_OK','ACW_JSON_STALE_RESULT_DISCARDED_OK','ACW_JSON_DUPLICATE_PRESERVED_OK','ACW_CLOSED_TABS_PROJECT_ISOLATION_OK')
    for file in root.rglob('*.json'):
        text=file.read_text();assert 'fixture-format-secret' not in text and 'fixture-secret-never-persist' not in text and 'fixture-environment-secret' not in text
    run(root,'wait:250;pselect:0;wait:450;usabilityrestore;quit','ACW_USABILITY_RESTART_REDACTION_OK')
    print('ACW_NATIVE_USABILITY_ROUNDTRIP_OK')

server.shutdown();server.server_close();thread.join(timeout=3)

with tempfile.TemporaryDirectory(prefix='acw-font-close-') as directory:
    root=Path(directory)
    run(root,'wait:250;showappearance;wait:150;fontpending;wait:100;quit')
    saved=json.loads((root/'projects.json').read_text())
    assert saved['preferences']['appearance']['editor_size']==19
    print('ACW_PENDING_FONT_INPUT_SAVED_ON_QUIT_OK')
