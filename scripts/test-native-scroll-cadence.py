#!/usr/bin/env python3
"""Observe native display scheduling during sustained wheel input, without forced draws."""
import argparse
import json
import os
import subprocess
import tempfile
from pathlib import Path

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--binary', type=Path, required=True)
parser.add_argument('--output', type=Path, required=True)
parser.add_argument('--assert-isolated', action='store_true')
parser.add_argument('--cache-only', action='store_true', help='Check wheel invalidation with cache-preserving manual draws; no cadence claims')
parser.add_argument('--model-only', action='store_true', help='Check cached-view invalidation without measuring cadence')
args = parser.parse_args()
script = (
    'wait:150;pcreate:Scroll cadence;wait:250;auditseed;await:body;'
    'flowshort;await:body;wait:200;tracefirst;tracemotion;wait:1000;'
    'scrolltrace:recent-runs-list,2000;wait:250;'
    'scrolltrace:flow-detail-content,2000;wait:100;scrollmodelcheck;quit'
)
if args.cache_only:
    script = script.replace('2000;', '2000,cache;')
if args.model_only:
    script = script[:script.index('scrolltrace:')] + 'scrollmodelcheck;quit'
with tempfile.TemporaryDirectory(prefix='acw-scroll-cadence-') as directory:
    result = subprocess.run(
        [str(args.binary)],
        env=dict(os.environ, ACW_DATA_DIR=directory, ACW_DEBUG_SCRIPT=script),
        capture_output=True, text=True, timeout=90,
    )


def records(prefix):
    return [json.loads(line[len(prefix):]) for line in result.stderr.splitlines()
            if line.startswith(prefix)]


observations = records('ACW_SCROLL_CADENCE ')
model = records('ACW_SCROLL_MODEL_INVALIDATION ')
args.output.write_text(json.dumps({
    'observations': observations, 'model_invalidation': model,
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
