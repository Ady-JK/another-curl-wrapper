#!/usr/bin/env python3
"""Bounded synthetic editable-line CPU scene observations; not presented FPS."""
import argparse,json,os,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument('--binary',type=Path,required=True)
p.add_argument('--output',type=Path,required=True)
a=p.parse_args()
cases=[(65536,'ascii'),(65536,'unicode'),(262144,'ascii'),(2097152,'ascii')]
steps=['wait:150','pcreate:Editable text fixture','wait:250','bodytest:setup','wait:150']
steps.extend(f'longtext:{n},{kind}' for n,kind in cases)
steps.append('quit')
with tempfile.TemporaryDirectory(prefix='acw-editable-text-') as d:
 r=subprocess.run([str(a.binary.resolve())],env=dict(os.environ,ACW_DATA_DIR=d,ACW_BODY_URL='http://127.0.0.1:9/fixture',ACW_DEBUG_SCRIPT=';'.join(steps)),capture_output=True,text=True,timeout=180)
rows=[json.loads(s.split(' ',1)[1]) for s in r.stderr.splitlines() if s.startswith('ACW_EDITABLE_LINE_SCENE ')]
a.output.write_text(json.dumps({'observations':rows,'presented_fps_measured':False},indent=2)+'\n')
if r.returncode or len(rows)!=len(cases):
 print(r.stderr[-6000:]);raise SystemExit('Editable-line fixture failed')
for row in rows: print(json.dumps(row))
