#!/usr/bin/env python3
"""Observe native display scheduling during sustained wheel input, without forced draws."""
import argparse
import json
import os
import sys
import subprocess
import tempfile
from pathlib import Path
from native_probe_activation import run_visible_probe
from native_metal_probe import summarize_presentations

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--assert-isolated', action='store_true')
parser.add_argument('--cache-only', action='store_true', help='Check wheel invalidation with cache-preserving manual draws; no cadence claims')
parser.add_argument('--model-only', action='store_true', help='Check cached-view invalidation without measuring cadence')
parser.add_argument('--frame-input',action='store_true',help='Dispatch one wheel update per GPUI display callback')
parser.add_argument('--metal-presented',action='store_true',help='Read actual Metal drawable times from the isolated observer build')
parser.add_argument('--require-120',action='store_true',help='Fail if any measured phase misses the 120 Hz new-scene target')
parser.add_argument('--font-picker', action='store_true', help='Measure two passes through the installed-font picker')
parser.add_argument('--metal-log', action='store_true', help='Enable HUD only for the disposable fixture process and retain its diagnostics')
args = parser.parse_args()
if args.frame_input and args.cache_only: parser.error('frame input requires normal presentation')
if args.metal_presented and (args.cache_only or args.model_only): parser.error('Metal presentation requires a sustained native phase')
if args.frame_input and args.model_only: parser.error('frame input requires a sustained native phase')
if args.require_120 and not (args.frame_input and args.metal_presented): parser.error('--require-120 needs --frame-input --metal-presented')
script = (
    'wait:150;pcreate:Scroll cadence;wait:250;auditseed;await:body;'
    'flowshort;await:body;wait:200;tracefirst;tracemotion;wait:1000;'
    'scrolltrace:recent-runs-list,2000;wait:250;'
    'scrolltrace:flow-detail-content,2000;wait:100;scrollmodelcheck;quit'
)
if args.font_picker:
    script=('wait:150;pcreate:Font cadence;wait:250;auditseed;await:body;'
            'widewindow;tracemotion;auditview:font-picker;wait:400;'
            'scrolltrace:font-picker,3000;auditwheel:font-picker,0,1000000,1;wait:250;'
            'scrolltrace:font-picker,3000;wait:100;fontmodelcheck;scrollmodelcheck;quit')
    if sys.platform == 'darwin': script=script.replace(';quit',';fontpreviewcheck;quit')
if args.frame_input:
    script=script.replace('2000;', '2000,frame;').replace('3000;', '3000,frame;')
if args.metal_presented: script=script.replace(';quit',';gpupresentreport;quit')
if args.cache_only:
    script = script.replace('2000;', '2000,cache;').replace('3000;', '3000,cache;')
if args.model_only:
    script = script[:script.index('scrolltrace:')] + 'scrollmodelcheck;quit'
with tempfile.TemporaryDirectory(prefix='acw-scroll-cadence-') as directory:
    process_env=dict(os.environ, ACW_DATA_DIR=directory, ACW_DEBUG_SCRIPT=script)
    process_env.pop('ACW_DEBUG_READY_FILE',None)
    if not args.cache_only: process_env['ACW_DEBUG_NATIVE_FRAMES']='1'
    else: process_env.pop('ACW_DEBUG_NATIVE_FRAMES',None)
    if args.metal_log: process_env.update(MTL_HUD_ENABLED='1',MTL_HUD_LOG_ENABLED='1')
    if args.cache_only:
        result = subprocess.run([str(args.binary.resolve())],env=process_env,
                                capture_output=True,text=True,timeout=90)
    else:
        result = run_visible_probe(args.binary,script,directory,environment=process_env)


if args.metal_log:
    args.output.with_suffix('.metal.log').write_text(result.stderr)

def records(prefix):
    return [json.loads(line[len(prefix):]) for line in result.stderr.splitlines()
            if line.startswith(prefix)]


observations = records('ACW_SCROLL_CADENCE ')
model = records('ACW_SCROLL_MODEL_INVALIDATION ')
gpu = records('ACW_GPU_PRESENT ')
presented = summarize_presentations(observations,gpu) if args.metal_presented else []
args.output.write_text(json.dumps({
    'observations': observations, 'model_invalidation': model,
    'setup_forced_draw': args.cache_only,
    'foreground_activation': ('none (cache/controller test)' if args.cache_only else
                              'PID-scoped AppKit activation on macOS; unchanged elsewhere'),
    'metal_presented_samples': gpu, 'presentation_summary': presented,
    'font_preview_cache': records('ACW_FONT_PREVIEW_CACHE '),
    'setup_forced_refresh': True,
}, indent=2) + '\n')
if result.returncode or len(observations) != (0 if args.model_only else 2) or len(model) != 1:
    print(result.stderr[-8000:])
    raise SystemExit('Cadence probe failed')
for observation in observations:
    print(json.dumps(observation))
    assert observation['input'] == 'gpui-event'
    assert observation['forced_draw'] == args.cache_only
    if not args.cache_only:
        assert observation['window_active'], 'Keep the Mac unlocked and the native test window visible'
        assert observation['display_callbacks'] > 10, 'No usable native display samples'
    assert observation['app_renders'] > 10, 'Input must cause sustained rendered updates'
    low, high = observation['sampled_offset_range_y']
    assert high - low > 0, 'Rendered content must move, even if a round trip ends at the start'

print('ACW_SCROLL_MODEL_INVALIDATION ' + json.dumps(model[0]))
if args.assert_isolated:
    assert all(model[0]['region_renders'].get(kind, 0) > 0 for kind in
               ['sidebar', 'request', 'response', 'flow-details']), 'Model changes must refresh every region'
    for observation in observations:
        counts = observation['region_renders']
        recent = observation['region'] == 'recent-runs-list'
        assert counts.get('sidebar' if recent else 'flow-details', 0) > 0
        assert counts.get('request', 0) == 0, 'Scrolling must not rebuild the request editor'
        if recent:
            assert counts.get('response', 0) == 0 and counts.get('flow-details', 0) == 0
        else:
            assert counts.get('sidebar', 0) == 0

if args.font_picker:
    for observation in observations:
        counts=observation['region_renders']
        assert counts.get('font-list',0)>0, 'Font list must render during scrolling'
        assert all(counts.get(kind,0)==0 for kind in ['sidebar','request','response','flow-details']), 'Font scrolling must reuse the workbench'
        assert observation['viewport'][3]==310, 'Font viewport geometry must stay unchanged'

    assert 'ACW_FONT_FILTER_RENDER_INVALIDATION_OK' in result.stderr
    assert 'ACW_FONT_FILTER_RESTORE_OK' in result.stderr
    if sys.platform=='darwin': assert 'ACW_FONT_PREVIEW_CACHE ' in result.stderr

if args.metal_presented:
    assert presented and len(presented)==len(observations) and all(p['valid'] for p in presented), 'No usable on-screen Metal samples'
    for summary in presented: print('ACW_PRESENTED '+json.dumps(summary))
    if args.require_120:
        assert all(p['target_met'] for p in presented), 'The 120 Hz new-scene target was not met; inspect the presentation summary'
