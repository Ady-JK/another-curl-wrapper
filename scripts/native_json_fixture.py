"""Deterministic loopback JSON fixture; generates payloads in bounded chunks."""
import zlib
from http.server import BaseHTTPRequestHandler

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
        length = 256*1024*1024+1 if shape == 'over' else self.server.body_size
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
