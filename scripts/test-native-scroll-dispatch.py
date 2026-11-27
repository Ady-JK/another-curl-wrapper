#!/usr/bin/env python3
"""Exercise GPUI's native wheel dispatcher in an isolated, offline test build.

GPUI 0.2.2 exposes Window::dispatch_event but its result type is pub(crate).
Only that type's visibility is changed in a temporary copy. No framework runtime
logic, registry configuration, repository dependency or lockfile is modified.
"""
import argparse,hashlib,json,os,shutil,subprocess,tempfile
from pathlib import Path
p=argparse.ArgumentParser()
p.add_argument('--output',type=Path,required=True)
p.add_argument('--layout',choices=['wide','compact','tiny','all'],default='wide')
p.add_argument('--group',choices=['core','chrome','all','details','regression','comprehensive','sustained','cache'],default='core')
p.add_argument('--frames',type=int,default=3)
p.add_argument('--large-font',action='store_true')
p.add_argument('--light',action='store_true')
p.add_argument('--dev-lab',action='store_true')
p.add_argument('--baseline-ref')
a=p.parse_args()
root=Path(__file__).resolve().parents[1]
lock_before=(root/'Cargo.lock').read_bytes()
host=next(line.split(': ',1)[1] for line in subprocess.check_output(['rustc','-vV'],text=True).splitlines() if line.startswith('host: '))
metadata=json.loads(subprocess.check_output(['cargo','metadata','--offline','--locked','--filter-platform',host,'--format-version','1'],cwd=root,text=True))
gpui=next(Path(v['manifest_path']).parent for v in metadata['packages'] if v['name']=='gpui' and v['version']=='0.2.2')
with tempfile.TemporaryDirectory(prefix='acw-scroll-dispatch-') as directory:
 temp=Path(directory)
 shutil.copytree(gpui,temp/'gpui')
 source=temp/'gpui/src/window.rs'
 text=source.read_text();needle='pub(crate) struct DispatchEventResult'
 assert text.count(needle)==1
 source.write_text(text.replace(needle,'#[allow(missing_docs)]\npub struct DispatchEventResult'))
 shutil.copytree(root/'src',temp/'src')
 if a.baseline_ref:
  for name in ['src/app/mod.rs','src/app/debug_script.rs','src/app/views/main_column.rs','src/app/views/redirect_flow.rs']:
   (temp/name).write_bytes(subprocess.check_output(['git','show',a.baseline_ref+':'+name],cwd=root))
  source=temp/'src/app/mod.rs';text=source.read_text().replace('mod debug_scroll_audit;','mod debug_scroll_audit;\n#[cfg(debug_assertions)]\nmod debug_scroll_trace;').replace('        let width = window.viewport_size().width.to_f64() as f32;','        #[cfg(debug_assertions)]\n        debug_scroll_trace::root_render();\n        let width = window.viewport_size().width.to_f64() as f32;');source.write_text(text)
  source=temp/'src/app/debug_script.rs';text=source.read_text().replace('                } else if let Some(spec) = step.strip_prefix("auditwheel:") {','                } else if step == "scrollmodelcheck" {\n                    super::debug_scroll_trace::model_check(&this,window,cx).await;\n                } else if let Some(spec) = step.strip_prefix("scrolltrace:") {\n                    super::debug_scroll_trace::run(spec,window,cx).await;\n                } else if let Some(spec) = step.strip_prefix("auditwheel:") {').replace('        if self.debug_scroll_extras(name, argument, cx) {','        if self.trace_setup(name,cx) {return;}\n        if self.debug_scroll_extras(name, argument, cx) {');source.write_text(text)
 shutil.copytree(root/'test-lab',temp/'test-lab',ignore=shutil.ignore_patterns('target','__pycache__'))
 shutil.copy2(root/'Cargo.lock',temp/'Cargo.lock')
 manifest=(root/'Cargo.toml').read_text().replace('gpui = { version = "0.2.2",',f'gpui = {{ path = "{temp}/gpui", version = "0.2.2",')
 assert manifest.count(f'path = "{temp}/gpui"')==3
 manifest=manifest.replace('[workspace]', '[workspace]\nexclude = ["gpui"]')
 (temp/'Cargo.toml').write_text(manifest)
 source=temp/'src/app/debug_scroll_audit.rs';text=source.read_text()
 start=text.index('        if key == "request-body" {',text.index('pub(super) fn wheel'))
 end=text.index('        let t = Instant::now();',start)
 text=text[:start]+'''        w.dispatch_event(gpui::PlatformInput::ScrollWheel(ScrollWheelEvent{
            position:at,delta:ScrollDelta::Pixels(point(px(dx),px(dy))),touch_phase:TouchPhase::Moved,..Default::default()
        }),cx);
'''+text[end:]
 text=text.replace('"input":"controller"','"input":"gpui-event"')
 # rustfmt may space JSON tokens, so cover both forms.
 text=text.replace('"input": "controller"','"input": "gpui-event"')
 source.write_text(text)
 source=temp/'src/app/debug_scroll_trace.rs';trace=source.read_text()
 start=trace.index('fn dispatch(');end=trace.index('pub(super) async fn run',start)
 trace=trace[:start]+'fn dispatch(w:&mut Window,key:&str,delta:f32,cx:&mut App) {\n    let bounds=crate::ui::scroll_audit::snapshot(key).expect("rendered region").bounds;\n    w.dispatch_event(gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent{position:bounds.center(),delta:gpui::ScrollDelta::Pixels(point(px(0.),px(delta))),touch_phase:gpui::TouchPhase::Moved,..Default::default()}),cx);\n}\n'+trace[end:]
 assert trace.count('const INPUT: &str = "controller";')==1
 trace=trace.replace('const INPUT: &str = "controller";','const INPUT: &str = "gpui-event";')
 source.write_text(trace)
 digest=hashlib.sha256()
 for file in sorted((temp/'src').rglob('*.rs')):
  digest.update(str(file.relative_to(temp)).encode());digest.update(file.read_bytes())
 fingerprint=digest.hexdigest()
 print('Building isolated wheel-dispatch test; framework runtime logic unchanged.',flush=True)
 try:
  subprocess.run(['cargo','build','--offline','--manifest-path',str(temp/'Cargo.toml'),'--target-dir',str(root/'target'),'--bin','acw','--jobs','2']+(['--features','dev-lab'] if a.dev_lab else []),cwd=temp,check=True)
  shutil.copy2(root/'target/debug/acw',temp/'acw-scroll-dispatch')
  if a.group in ['sustained','cache']:
   subprocess.run(['python3',str(root/'scripts/test-native-scroll-cadence.py'),'--binary',str(temp/'acw-scroll-dispatch'),'--output',str(a.output.resolve())]+([] if a.baseline_ref else ['--assert-isolated'])+(['--cache-only'] if a.group=='cache' else []),cwd=root,check=True)
   evidence=json.loads(a.output.read_text());evidence.update(source_sha256=fingerprint,baseline_ref=a.baseline_ref,development_tools=a.dev_lab);a.output.write_text(json.dumps(evidence,indent=2)+'\n')
  for layout in ([] if a.group in ['sustained','cache'] else (['wide','compact','tiny'] if a.layout=='all' else [a.layout])):
   output=a.output.resolve()
   if a.layout=='all': output=output.with_stem(output.stem+'-'+layout)
   for group in (['all','details'] if a.group=='comprehensive' else [a.group]):
    destination=output.with_stem(output.stem+'-'+group) if a.group=='comprehensive' else output
    subprocess.run(['python3',str(root/'scripts/test-native-scroll.py'),'--binary',str(temp/'acw-scroll-dispatch'),'--input-kind','gpui-event','--layout',layout,'--group',group,'--frames',str(a.frames),'--output',str(destination)]+(['--large-font'] if a.large_font else [])+(['--light'] if a.light else []),cwd=root,check=True)
    evidence=json.loads(destination.read_text());evidence['source_sha256']=fingerprint;evidence['framework_visibility_only']=True;destination.write_text(json.dumps(evidence,indent=2)+'\n')
 finally:
  assert (root/'Cargo.lock').read_bytes()==lock_before,'Repository lockfile changed'
  # Restore the ordinary native artifact after the isolated instrumented build.
  subprocess.run(['cargo','build','--offline','--locked','--workspace','--jobs','2'],cwd=root,check=True)
