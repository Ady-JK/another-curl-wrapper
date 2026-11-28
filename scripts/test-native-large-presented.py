#!/usr/bin/env python3
"""Actual on-screen presentation of explicit local large JSON fixtures on macOS.

Requires the temporary native Metal observer build from the dispatch wrapper.
Payloads are generated in bounded chunks on loopback and never saved.
"""
import argparse
from http.server import ThreadingHTTPServer
import json
from pathlib import Path
import sys
import tempfile
import threading

from native_json_fixture import Fixture
from native_metal_probe import summarize_presentations
from native_probe_activation import run_visible_probe

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--size-mib', type=int, default=255)
parser.add_argument('--shape', choices=['records', 'string', 'tiny', 'gzip', 'all'], default='all')
parser.add_argument('--require-120', action='store_true')
args = parser.parse_args()
if sys.platform != 'darwin':
    parser.error('Actual Metal presentation requires macOS')
if not 1 <= args.size_mib <= 255:
    parser.error('--size-mib must be between 1 and 255')
size = args.size_mib * 1024 * 1024
args.output.parent.mkdir(parents=True, exist_ok=True)
report = dict(size_bytes=size, measurement='Metal presentedTime with scene revisions',
              input='in-process GPUI wheel events paced by native display callbacks',
              setup_forced_draw=False, setup_forced_refresh=True,
              payloads_saved=False, status='running', shapes=[])


def save():
    args.output.write_text(json.dumps(report, indent=2)+'\n')


def records(stderr, prefix):
    return [json.loads(line[len(prefix):]) for line in stderr.splitlines()
            if line.startswith(prefix)]


server = ThreadingHTTPServer(('127.0.0.1', 0), Fixture)
server.body_size = size
thread = threading.Thread(target=server.serve_forever, daemon=True)
thread.start()
try:
    target_misses = []
    for shape in (['records', 'string', 'tiny', 'gzip'] if args.shape == 'all' else [args.shape]):
        steps = (f'pcreate:Large presentation;await:project;'
                 f'largeprepare:http://127.0.0.1:{server.server_port}/{shape};await:body;'
                 f'largeview;await:bodyview;largecheck:{size};largemiddle;wait:250;'
                 'scrolltrace:response-body,3000,frame;wait:150;')
        expected = 1
        if shape == 'records':
            steps += ('largecolors;largeraw;await:body;theme:light;bodyfont:22;wait:300;'
                      f'await:bodyview;largecheck:{size};largemiddle;wait:250;'
                      'scrolltrace:response-body,3000,frame;wait:150;largecolors;')
            expected = 2
        steps += 'gpupresentreport;quit'
        with tempfile.TemporaryDirectory(prefix='acw-large-presented-') as directory:
            result = run_visible_probe(args.binary, steps, directory, timeout=180)
        phases = records(result.stderr, 'ACW_SCROLL_CADENCE ')
        samples = records(result.stderr, 'ACW_GPU_PRESENT ')
        summary = summarize_presentations(phases, samples)
        observation = dict(shape=shape, observations=phases, presentation_summary=summary,
                           metal_presented_samples=samples, process_returncode=result.returncode)
        report['shapes'].append(observation)
        save()
        if result.returncode or len(phases) != expected or len(samples) != 1:
            print(result.stderr[-5000:])
            raise RuntimeError(f'{shape}: native large-response fixture did not finish')
        for phase in phases:
            assert phase['input'] == 'gpui-event' and phase['input_schedule'] == 'display-frame'
            assert not phase['forced_draw'] and not phase['forced_refresh']
            assert phase['window_active'], 'ACW must remain visible and active'
            low, high = phase['sampled_offset_range_y']
            assert high > low, 'Displayed response must move while scrolling'
            assert min(phase['viewport'][2:]) > 0, 'Response viewport must have positive dimensions'
        assert len(summary) == expected and all(p['valid'] for p in summary)
        if shape == 'records':
            assert result.stderr.count('ACW_LARGE_SYNTAX_ROLES_OK') == 2
        print('ACW_LARGE_PRESENTED '+json.dumps(dict(shape=shape, phases=summary)), flush=True)
        if args.require_120:
            if not all(p['target_met'] for p in summary):
                target_misses.append(shape)
    assert not target_misses, f'120 Hz new-scene target not met: {", ".join(target_misses)}'
    report['status'] = 'passed'
except Exception as error:
    report.update(status='failed', error=str(error))
    raise
finally:
    save()
    server.shutdown()
    server.server_close()
    thread.join(timeout=3)
