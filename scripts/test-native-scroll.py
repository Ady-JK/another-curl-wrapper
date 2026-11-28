#!/usr/bin/env python3
"""Native controller/scene scrolling evidence; no OS input or user workspace data."""
import argparse,json,os,subprocess,tempfile
from pathlib import Path
parser=argparse.ArgumentParser()
parser.add_argument('--binary',type=Path)
parser.add_argument('--input-kind',choices=['controller','gpui-event'],default='controller')
parser.add_argument('--output',type=Path,required=True)
parser.add_argument('--frames',type=int,default=3)
parser.add_argument('--group',choices=['core','chrome','all','details','regression'],default='core')
parser.add_argument('--layout',choices=['wide','compact','tiny'],default='wide')
parser.add_argument('--large-font',action='store_true')
parser.add_argument('--light',action='store_true')
args=parser.parse_args()
binary=args.binary or Path(__file__).resolve().parents[1]/'target/debug/acw'
steps=['wait:150','pcreate:Scrolling audit','wait:250','auditseed','wait:400','await:body',f'{args.layout}window','wait:200']
cases=[('params','request-params'),('headers','request-headers'),('auth','auth-tab'),('body','request-body'),('body-json','request-body'),('body-xml','request-body'),('body-form','request-form-fields'),('body-multipart','request-multipart-fields'),('body-binary','binary-file-control'),('curl','curl-text'),('options','settings-tab'),('response-body','response-body'),('response-headers','response-headers'),('timeline','timeline'),('tls','tls-details'),('connection','connection-panel'),('overview','collection-overview'),('capture-request','capture-list'),('capture-response','capture-message'),('general','app-settings-content'),('appearance','app-settings-content'),('network','app-settings-content'),('about','app-settings-content'),('environments','environment-rows'),('environment-picker','environment-picker-list'),('font-picker','font-picker'),('project-settings','scope-settings-content'),('collection-settings','scope-settings-content'),('picker','project-list')]
chrome=[('params',key) for key in ['request-tree','recent-runs-list','request-tabs','request-editor-tabs','response-editor-tabs']]
details=[('auth-bearer','auth-tab'),('auth-apikey','auth-tab'),('scope-basic','scope-settings-content'),('scope-bearer','scope-settings-content'),('scope-apikey','scope-settings-content'),('env-list','environment-list'),('palette','command-palette'),('move','organization-body'),('import','curl-import-content'),('flow','flow-hops'),('flow-details','flow-detail-content'),('flow-url','flow-detail-url'),('flow-next','flow-detail-next-url'),('flow-return','flow-hops'),('resize-sidebar','request-tree'),('resize-request','request-params'),('resize-headers','response-headers'),('resize-tls','tls-details'),('resize-capture','capture-message')]
if args.group=='regression': cases=[c for c in details if c[0].startswith('flow')]
elif args.group=='details': cases=[c for c in details if not c[0].startswith('flow')]+[c for c in details if c[0].startswith('flow')]
elif args.group=='chrome': cases=chrome
elif args.group=='all': cases+=chrome
cases=[c for c in cases if c[0]!='picker']+([('picker','project-list')] if args.group not in ['chrome','details','regression'] else [])
if args.large_font: steps+=['auditfont','wait:150']
if args.light: steps+=['theme:light','wait:150']
if args.group in ['details','regression'] and args.input_kind=='gpui-event':
 cases.insert(0,('nested-field','nested-value'))
for view,key in cases:
 if view=='nested-field':
  steps+=['auditcase:'+args.layout+'/nested-field','auditview:params','auditsingleline','wait:150','auditwheel:nested-value,1.5,-12.5,1','auditnestedcheck','wait:100']
  continue
 prefix=[f'auditview:{view}']
 if view in ['body-json','body-xml']: prefix=['auditview:body','bodytest:'+('scrolljson' if view=='body-json' else 'scrollxml'),'wait:350']
 elif view=='curl': prefix=['auditview:curl','bodytest:scrollplain','wait:350']
 elif view=='body-binary': prefix=['auditview:body','bodytest:scrollbinary']
 elif view in ['body-form','body-multipart']: prefix=['auditview:body','bodytest:'+('scrollmulti' if view=='body-multipart' else 'scroll')]
 elif view.startswith('auth-'): prefix=['auditview:auth','authkind:'+view.split('-')[1]]
 elif view.startswith('scope-'): prefix=['auditview:collection-settings','auditoverlay:'+view]
 elif view=='env-list': prefix=['auditview:environments']
 elif view in ['palette','move','import']: prefix=['auditview:params','auditoverlay:'+view,'wait:300']
 elif view=='flow': prefix=['flowlong','await:body','wait:200']
 elif view=='flow-details': prefix=['flowexpiredselect']
 elif view=='flow-url': prefix=['auditreveal:flow-detail-url','wait:100']
 elif view=='flow-next': prefix=['auditreveal:flow-detail-next-url','wait:100']
 elif view=='flow-return': prefix=['auditflowreturn','wait:100']
 elif view.startswith('resize-'):
  surface={'sidebar':'params','request':'params','headers':'response-headers','tls':'tls','capture':'capture-response'}[view.split('-')[1]]
  region='sidebar' if view=='resize-sidebar' else ('capture' if view=='resize-capture' else 'request')
  prefix=['auditview:'+surface,'wait:100','auditresize:'+region]
 horizontal=key in ['flow-detail-url','flow-detail-next-url']
 def gesture(delta,count): return f'auditwheel:{key},{delta if horizontal else 0},{0 if horizontal else delta},{count}'
 steps.extend([f'auditcase:{args.layout}/{view}']+prefix+['wait:100',gesture(1000000,1),gesture(-12.5,args.frames),gesture(-1000000,1)])
 if view=='params' and key=='request-params':
  steps.extend(['auditfocus','wait:150','auditfocuscheck:before','wait:100',f'auditwheel:{key},0,-1000000,1','wait:100','auditfocuscheck','wait:100','auditaddrow','wait:150','auditaddcheck','wait:100'])
steps.append('quit')
with tempfile.TemporaryDirectory(prefix='acw-scroll-audit-') as directory:
 result=subprocess.run([str(binary)],env=dict(os.environ,ACW_DATA_DIR=directory,ACW_DEBUG_SCRIPT=';'.join(steps)),capture_output=True,text=True,timeout=300)
 output=[];case=None;other_moved=[]
 for line in result.stderr.splitlines():
  if line.startswith('ACW_SCROLL_OTHER_MOVED '):other_moved.append(line)
  if line.startswith('ACW_SCROLL_CASE '):case=line.split(' ',1)[1]
  if line.startswith('ACW_SCROLL_EVIDENCE '):
   value=json.loads(line.split(' ',1)[1]);value['case']=case;output.append(value)
 args.output.write_text(json.dumps({'layout':args.layout,'input':args.input_kind,'large_font':args.large_font,'light':args.light,'other_moved':other_moved,'observations':output},indent=2)+'\n')
 if result.returncode or len(output)!=len(cases)*3-2*sum(1 for v,k in cases if v=='nested-field')+sum(1 for v,k in cases if v=='params' and k=='request-params'):
  print(result.stderr[-12000:]);raise SystemExit(f'Incomplete scrolling audit: {len(output)}/{len(cases)*3-2*sum(1 for v,k in cases if v=='nested-field')+sum(1 for v,k in cases if v=='params' and k=='request-params')}')
 for value in output:
  if value['samples']==args.frames:print(json.dumps(value))
 unexpected=[line for line in other_moved if 'target=nested-value other=request-params ' not in line]
 if args.input_kind=='gpui-event': assert not unexpected, f'Nested scrolling moved another region: {other_moved}'
 if any(v=='nested-field' for v,k in cases): assert 'ACW_SCROLL_DIAGONAL_PARENT_OK' in result.stderr
 for v in output:
  axis=0 if v['key'] in ['request-tabs','request-editor-tabs','response-editor-tabs','flow-detail-url','flow-detail-next-url'] else 1
  if v['key'] in ['flow-detail-url','flow-detail-next-url']: assert v['max'][0]>100, f'Long URL not horizontally accessible: {v}'
  after=abs(v['after'][axis]); before=abs(v['before'][axis]); maximum=v['max'][axis]
  drive=v['delta'][0] or v['delta'][1]
  if drive>100000: assert after<1, f'Top edge not reachable: {v}'
  elif drive<-100000: assert abs(after-maximum)<1, f'Bottom edge not reachable: {v}'
  elif maximum>0: assert abs(after-min(maximum,before+12.5*v['samples']))<1, f'Wheel delta lost: {v}'
  if v['key']=='request-tabs':
   start,end,count=v['source_range']
   assert end-start>=2, f'Overscroll left the viewport unmounted: {v}'
   if drive>100000: assert start==0
   if drive<-100000: assert end==count
  assert v['input']==args.input_kind, 'Unexpected input path'
  assert v['forced_refresh']==(args.input_kind=='controller'), 'GPUI wheel scenes must honor view caches'
  if drive<-100000 and v['children'] and v['key']!='request-tabs':
   assert v['bottom']==v['children']-1, f"Unreachable last item: {v}"
 print(f'ACW_SCROLL_AUDIT_COMPLETE cases={len(cases)} observations={len(output)}')
