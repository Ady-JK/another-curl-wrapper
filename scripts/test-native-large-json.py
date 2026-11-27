#!/usr/bin/env python3
"""Explicit local large-response validation; generated in bounded chunks, never saved."""
import argparse
import os
from pathlib import Path
import resource
import subprocess
import sys
import time
import tempfile
import threading
import zlib
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

args = argparse.ArgumentParser()
args.add_argument('--size-mib', type=int, default=255)
args.add_argument('--shape', choices=['records','string','tiny','gzip','all'], default='records')
options = args.parse_args()
assert 1 <= options.size_mib <= 255
size = options.size_mib * 1024 * 1024
binary = Path(__file__).resolve().parents[1] / 'target/debug' / ('acw.exe' if os.name == 'nt' else 'acw')
record = b'{"id":129.00,"name":"local\\u2615","active":true,"value":null,"tags":[1,2,3]},'
tail = b'TAIL_SENTINEL'
def chunks(shape, length):
    if shape == 'string':
        yield b'"'
        remaining = length - len(tail) - 2
        while remaining:
            count = min(65536, remaining); yield b'x' * count; remaining -= count
        yield tail + b'"'
    elif shape == 'tiny':
        yield b'['
        count = (length - 3) // 2
        block = b'0,' * 32768
        while count >= 32768: yield block; count -= 32768
        yield b'0,' * count
        yield b'0]' + b' ' * ((length - 3) % 2)
    else:
        prefix, suffix = b'{"rows":[', b'0],"padding":"'
        count = (length - len(prefix) - len(suffix) - len(tail) - 2) // len(record)
        padding = length - len(prefix) - len(suffix) - len(tail) - 2 - count * len(record)
        yield prefix
        block = record * 256
        while count >= 256: yield block; count -= 256
        yield record * count
        yield suffix + b'x' * padding + tail + b'"}'

class Fixture(BaseHTTPRequestHandler):
    protocol_version = 'HTTP/1.1'
    def do_GET(self):
        shape = self.path.strip('/')
        length = 256*1024*1024+1 if shape == 'over' else size
        self.send_response(200)
        self.send_header('Content-Type','application/json')
        if shape == 'gzip':
            self.send_header('Content-Encoding','gzip')
            self.send_header('Connection','close')
            self.close_connection = True
        else: self.send_header('Content-Length',str(length))
        self.end_headers()
        compressor = zlib.compressobj(wbits=31) if shape == 'gzip' else None
        try:
            for part in chunks('string' if shape == 'over' else shape, length):
                wire = compressor.compress(part) if compressor else part
                if wire: self.wfile.write(wire)
            if compressor: self.wfile.write(compressor.flush())
        except (BrokenPipeError, ConnectionResetError): pass
    def log_message(self, *args): pass

def run(root, script, *markers):
    with tempfile.TemporaryFile(mode='w+b') as log:
        process = subprocess.Popen([str(binary)], env=dict(os.environ, ACW_DATA_DIR=str(root), ACW_DEBUG_SCRIPT=script), stdout=subprocess.DEVNULL, stderr=log, text=True)
        began=time.monotonic();offset=0;pending=b''
        while process.poll() is None:
            if time.monotonic()-began>240:
                process.kill();process.wait();raise SystemExit('Native fixture timed out')
            part=os.pread(log.fileno(), 1024*1024, offset);offset+=len(part)
            lines=(pending+part).split(b'\n');pending=lines.pop()
            for line in (line.decode('utf-8',errors='replace') for line in lines):
                if line.startswith('ACW_'): print(line,flush=True)
            time.sleep(.25)
        output=os.pread(log.fileno(), os.fstat(log.fileno()).st_size, 0).decode('utf-8',errors='replace')
        if process.returncode or any(m not in output for m in markers):
            print(output[-9000:]);raise SystemExit('Native large JSON workflow failed')
        for line in (pending+os.pread(log.fileno(),1024*1024,offset)).decode('utf-8',errors='replace').splitlines():
            if line.startswith('ACW_'):print(line,flush=True)

server = ThreadingHTTPServer(('127.0.0.1',0),Fixture)
thread = threading.Thread(target=server.serve_forever, daemon=True); thread.start()
try:
    shapes = ['records','string','tiny','gzip'] if options.shape == 'all' else [options.shape]
    for shape in shapes:
        with tempfile.TemporaryDirectory(prefix='acw-large-json-') as directory:
            root = Path(directory)
            base = f'http://127.0.0.1:{server.server_port}'
            script = f'wait:250;pcreate:Large local fixture;wait:350;largeprepare:{base}/{shape};wait:100;await:body;wait:250;largecheck:{size};largemiddle;wait:200;largescroll;await:frames;largereport:{shape}-pretty;largebottom;wait:200;largebottomcheck;'
            if shape != 'tiny':
                script += 'find:TAIL_SENTINEL;await:search;wait:100;largesearchcheck;largeclosedfind;wait:80;'
            if shape == 'records':
                script += f'largecolors;largeraw;await:body;wait:250;largecheck:{size};largemiddle;wait:150;largescroll;await:frames;largereport:records-raw;largecolors;theme:light;wait:180;largecheck:{size};bodyfont:22;wait:180;largecheck:{size};largemiddle;wait:100;largehorizontal;wait:100;largescroll;await:frames;largereport:raw-light-font22;largecolors;'
            script += f'largecancel;wait:150;largeclear;wait:100;largeprepare:{base}/over;wait:100;await:body;largelimit;quit'
            run(root,script,'ACW_NATIVE_LARGE_JSON_OK','ACW_LARGE_CONTINUOUS_LAST_ROW_OK','ACW_NATIVE_SCROLL_OBSERVATION','ACW_LARGE_BODY_LIMIT_ENFORCED_OK','ACW_LARGE_PRESENTATION_CANCEL_OK')
    rss = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss
    print(f'ACW_LARGE_NATIVE_PEAK_CHILD_RSS_MIB={rss/(1024*1024 if sys.platform=="darwin" else 1024):.1f}')
finally:
    server.shutdown(); server.server_close(); thread.join(timeout=3)
