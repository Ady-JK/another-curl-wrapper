#!/usr/bin/env python3
"""Functional Flow virtualization/selection checks; synthetic metadata, no network traffic."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

binary=Path(__file__).resolve().parents[1]/'target/debug'/('acw.exe' if os.name=='nt' else 'acw')
def run(root,script,*markers):
    result=subprocess.run([str(binary)],env=dict(os.environ,ACW_DATA_DIR=str(root),ACW_DEBUG_SCRIPT=script),capture_output=True,text=True,timeout=40)
    if result.returncode or any(m not in result.stderr for m in markers):
        print(result.stderr[-6000:]);raise SystemExit('Native Flow UI workflow failed')
    print('\n'.join(line for line in result.stderr.splitlines() if line.startswith('ACW_')))
with tempfile.TemporaryDirectory(prefix='acw-flow-ui-') as directory:
    root=Path(directory)
    run(root,'wait:250;pcreate:Flow UI;wait:350;flowlong;wait:350;flowvirtualcheck;flowwidthcheck;flowend;wait:200;flowendcheck;flowvirtualcheck;flowexpiredselect;wait:200;flowvirtualcheck;flowclosecheck;wait:150;theme:light;wait:180;flowvirtualcheck;flowlargefonts;wait:180;flowvirtualcheck;flowwidthcheck;flowwidthcheck;flowend;wait:200;flowendcheck;flowretainedselect;wait:180;flowopenretained;wait:180;flowback;wait:180;flowendcheck;flowvirtualcheck;flowsettingscheck;wait:200;pcreate:Other;wait:350;flowemptycache;pselect:0;wait:350;flowvirtualcheck;quit','ACW_FLOW_VISIBLE_ROWS_AND_CACHE_OK','ACW_FLOW_SCROLL_REACHES_LAST_HOP_OK','ACW_FLOW_EXPIRED_HOP_DETAILS_NO_SEND_OK','ACW_FLOW_PLACEMENT_SETTINGS_AND_RESIZE_OK','ACW_FLOW_PROJECT_CACHE_ISOLATION_OK')
    catalog=json.loads((root/'projects.json').read_text())
    assert catalog['preferences']['view']['flow_detail_height']==240
    run(root,'wait:250;flowuiprefs;pselect:0;wait:350;flowuiprefs;quit','ACW_FLOW_INSPECTOR_SIZE_RESTART_OK')
    run(root,'wait:250;pselect:0;wait:350;flowshort;wait:300;flowwidthcheck;compactwindow;wait:300;flowwidthcheck;widewindow;wait:250;flowwidthcheck;drawerstart;wait:45;drawermid;wait:220;drawerclosed;draweropen;wait:45;drawermid;drawerreverse;wait:220;drawerclosed;drawermotionoff;recentcollapse;wait:200;quit','ACW_FLOW_RIGHT_ALIGNED_TIMING_OK','ACW_DRAWER_MID_TRANSITION_OK','ACW_DRAWER_CLOSED_GEOMETRY_OK','ACW_DRAWER_REVERSAL_OK','ACW_DRAWER_REDUCED_MOTION_OK','ACW_RECENT_COLLAPSE_RETAINS_SIZE_OK')
    run(root,'wait:250;recentrestore;pselect:0;wait:350;recentrestore;quit','ACW_RECENT_COLLAPSE_RESTART_OK')
    print('ACW_NATIVE_FLOW_VIRTUALIZATION_ROUNDTRIP_OK')
