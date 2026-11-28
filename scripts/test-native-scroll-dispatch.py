#!/usr/bin/env python3
"""Exercise GPUI's native wheel dispatcher in an isolated, offline test build.

GPUI 0.2.2 exposes Window::dispatch_event but its result type is pub(crate).
By default only that type's visibility changes in a temporary copy. The optional
Metal observer also adds bounded scene counters and presented-time callbacks. It
does not change renderer scheduling, shaders or synchronization. Registry sources,
configuration, repository dependencies and the lockfile remain untouched.
"""
import argparse,hashlib,json,os,shutil,subprocess,tempfile,sys
from pathlib import Path
from native_metal_probe import instrument_gpui
p=argparse.ArgumentParser()
p.add_argument('--output',type=Path,required=True)
p.add_argument('--layout',choices=['wide','compact','tiny','all'],default='wide')
p.add_argument('--group',choices=['core','chrome','all','details','regression','comprehensive','sustained','cache','native','text','large'],default='core')
p.add_argument('--size-mib',type=int,default=255,help='Explicit local JSON size for --group large, from 1 to 255 MiB')
p.add_argument('--frames',type=int,default=3)
p.add_argument('--large-font',action='store_true')
p.add_argument('--light',action='store_true')
p.add_argument('--dev-lab',action='store_true')
p.add_argument('--baseline-ref')
p.add_argument('--frame-input',action='store_true')
p.add_argument('--metal-presented',action='store_true',help='Observe actual Metal presentation in the temporary GPUI copy')
p.add_argument('--require-120',action='store_true')
p.add_argument('--font-picker',action='store_true',help='Probe font-picker cold and warm scrolling instead of the workbench')
p.add_argument('--metal-log',action='store_true',help='Capture process-local Metal HUD diagnostics during cadence measurement')
p.add_argument('--renderer',choices=['configured','native-metal','blade'],default='configured',help='Isolated macOS renderer comparison; shipping features are untouched')
p.add_argument('--optimized',action='store_true',help='Optimize code while retaining diagnostic fixture controllers; not a shipping-release FPS claim')
a=p.parse_args()
if a.font_picker and a.group not in ['sustained','cache']: p.error('--font-picker requires --group sustained or cache')
if a.metal_log and a.group!='sustained': p.error('--metal-log requires --group sustained')
if a.metal_presented and a.baseline_ref: p.error('presentation observation uses current source; use --renderer for backend comparisons')
if a.frame_input and a.group not in ['sustained','large']: p.error('--frame-input requires --group sustained or large')
if a.metal_presented and (a.group not in ['sustained','large'] or sys.platform!='darwin' or a.renderer=='blade'): p.error('--metal-presented requires macOS native Metal and --group sustained or large')
if a.require_120 and not (a.frame_input and a.metal_presented): p.error('--require-120 needs --frame-input --metal-presented')
if a.group=='large' and not (a.optimized and a.frame_input and a.metal_presented): p.error('--group large requires --optimized --frame-input --metal-presented')
if not 1<=a.size_mib<=255: p.error('--size-mib must be between 1 and 255')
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
  # The current trace shares its font-query regression with a separate module.
  # Older source snapshots may still call its former location.
  source=temp/'src/app/mod.rs';text=source.read_text()
  if 'mod debug_font_query;' not in text:
   text=text.replace('mod debug_scroll_trace;', 'mod debug_scroll_trace;\n#[cfg(debug_assertions)]\nmod debug_font_query;')
   source.write_text(text)
  source=temp/'src/app/debug_script.rs';source.write_text(source.read_text().replace('super::debug_scroll_trace::font_query_check(', 'super::debug_font_query::run('))
 shutil.copytree(root/'test-lab',temp/'test-lab',ignore=shutil.ignore_patterns('target','__pycache__'))
 shutil.copy2(root/'Cargo.lock',temp/'Cargo.lock')
 manifest=(root/'Cargo.toml').read_text().replace('gpui = { version = "0.2.2",',f'gpui = {{ path = "{temp}/gpui", version = "0.2.2",')
 assert manifest.count(f'path = "{temp}/gpui"')==3
 if a.renderer=='native-metal':
  assert 'apple-darwin' in host,'Native Metal comparison requires macOS'
  manifest=manifest.replace('features = ["font-kit", "macos-blade"]','features = ["font-kit", "runtime_shaders"]')
  assert 'features = ["font-kit", "runtime_shaders"]' in manifest,'Expected pinned macOS Metal features'
 if a.renderer=='blade':
  assert 'apple-darwin' in host,'Blade comparison requires macOS'
  manifest=manifest.replace('features = ["font-kit", "runtime_shaders"]','features = ["font-kit", "macos-blade"]')
  assert 'features = ["font-kit", "macos-blade"]' in manifest
 manifest=manifest.replace('[workspace]', '[workspace]\nexclude = ["gpui"]')
 if a.optimized:
  manifest+='\n[profile.perf]\ninherits = \"release\"\ndebug-assertions = true\ndebug = 1\nstrip = \"none\"\n'
 (temp/'Cargo.toml').write_text(manifest)
 source=temp/'src/app/debug_script.rs';legacy=source.read_text();legacy=legacy.replace('cx.update_window(window, |_, w, cx| {\n                        super::debug_scroll_audit::wheel(spec, w, cx)\n                    })\n                    .unwrap();','super::debug_scroll_audit::wheel(spec, window, cx).await;');source.write_text(legacy)
 source=temp/'src/app/debug_scroll_audit.rs';text=source.read_text()
 start=text.index('fn dispatch_wheel(');end=text.index('pub(super) async fn wheel',start)
 text=text[:start]+'fn dispatch_wheel(w:&mut Window,_key:&str,dx:f32,dy:f32,at:gpui::Point<gpui::Pixels>,cx:&mut App) {\n    w.dispatch_event(gpui::PlatformInput::ScrollWheel(ScrollWheelEvent{\n        position:at,delta:ScrollDelta::Pixels(point(px(dx),px(dy))),touch_phase:TouchPhase::Moved,..Default::default()\n    }),cx);\n}\n'+text[end:]
 assert text.count('const SCENE_INPUT: &str = "controller";')==1
 text=text.replace('const SCENE_INPUT: &str = "controller";','const SCENE_INPUT: &str = "gpui-event";')
 source.write_text(text)
 source=temp/'src/app/debug_scroll_trace.rs';trace=source.read_text()
 start=trace.index('fn dispatch(');end=trace.index('pub(super) async fn run',start)
 trace=trace[:start]+'fn dispatch(w:&mut Window,key:&str,delta:f32,cx:&mut App) {\n    let bounds=crate::ui::scroll_audit::snapshot(key).expect("rendered region").bounds;\n    w.dispatch_event(gpui::PlatformInput::ScrollWheel(gpui::ScrollWheelEvent{position:bounds.center(),delta:gpui::ScrollDelta::Pixels(point(px(0.),px(delta))),touch_phase:gpui::TouchPhase::Moved,..Default::default()}),cx);\n}\n'+trace[end:]
 assert trace.count('const INPUT: &str = "controller";')==1
 trace=trace.replace('const INPUT: &str = "controller";','const INPUT: &str = "gpui-event";')
 source.write_text(trace)
 if a.metal_presented:
  assert 'features = ["font-kit", "runtime_shaders"]' in manifest,'Native Metal must be selected'
  instrument_gpui(temp)
 digest=hashlib.sha256()
 for file in sorted((temp/'src').rglob('*.rs')):
  digest.update(str(file.relative_to(temp)).encode());digest.update(file.read_bytes())
 fingerprint=digest.hexdigest()
 manifest_fingerprint=hashlib.sha256((root/'Cargo.toml').read_bytes()).hexdigest()
 print('Building isolated wheel-dispatch test; framework renderer control flow unchanged.',flush=True)
 try:
  subprocess.run(['cargo','build','--offline','--manifest-path',str(temp/'Cargo.toml'),'--target-dir',str(root/'target'),'--bin','acw','--jobs','2']+(['--features','dev-lab'] if a.dev_lab else [])+(['--profile','perf'] if a.optimized else []),cwd=temp,check=True)
  shutil.copy2(root/('target/perf/acw' if a.optimized else 'target/debug/acw'),temp/'acw-scroll-dispatch')
  if a.group in ['sustained','cache']:
   subprocess.run(['python3',str(root/'scripts/test-native-scroll-cadence.py'),'--binary',str(temp/'acw-scroll-dispatch'),'--output',str(a.output.resolve())]+([] if a.baseline_ref or a.font_picker else ['--assert-isolated'])+(['--cache-only'] if a.group=='cache' else [])+(['--metal-log'] if a.metal_log else [])+(['--font-picker'] if a.font_picker else [])+(['--frame-input'] if a.frame_input else [])+(['--metal-presented'] if a.metal_presented else [])+(['--require-120'] if a.require_120 else []),cwd=root,check=True)
   evidence=json.loads(a.output.read_text());evidence.update(presentation_observer=a.metal_presented,source_sha256=fingerprint,baseline_ref=a.baseline_ref,development_tools=a.dev_lab,optimized_diagnostics=a.optimized,renderer=a.renderer,source_manifest_sha256=manifest_fingerprint);a.output.write_text(json.dumps(evidence,indent=2)+'\n')
  if a.group=='text':
   subprocess.run(['python3',str(root/'scripts/test-native-long-text.py'),'--binary',str(temp/'acw-scroll-dispatch'),'--output',str(a.output.resolve())],cwd=root,check=True)
   evidence=json.loads(a.output.read_text());evidence.update(source_sha256=fingerprint,optimized_diagnostics=a.optimized,renderer=a.renderer,source_manifest_sha256=manifest_fingerprint);a.output.write_text(json.dumps(evidence,indent=2)+'\n')
  if a.group=='large':
   # Read only this invocation's report, never relabel an older output as current.
   pending=temp/'large-presentation.json'
   result=subprocess.run(['python3',str(root/'scripts/test-native-large-presented.py'),'--binary',str(temp/'acw-scroll-dispatch'),'--output',str(pending),'--size-mib',str(a.size_mib)]+(['--require-120'] if a.require_120 else []),cwd=root)
   if not pending.exists(): raise RuntimeError('Large presentation runner did not produce a current report')
   evidence=json.loads(pending.read_text());evidence.update(presentation_observer=True,source_sha256=fingerprint,optimized_diagnostics=a.optimized,renderer=a.renderer,source_manifest_sha256=manifest_fingerprint);a.output.write_text(json.dumps(evidence,indent=2)+'\n')
   result.check_returncode()
  if a.group=='native':
   shutil.copytree(root/'scripts',temp/'scripts')
   (temp/'target/debug').mkdir(parents=True)
   shutil.copy2(temp/'acw-scroll-dispatch',temp/'target/debug/acw')
   workflows=['projects','comfort','chrome','removal','redirects','flow-ui','scoped-auth','bodies']
   for workflow in workflows:
    subprocess.run(['python3',str(temp/'scripts'/('test-native-'+workflow+'.py'))],cwd=temp,check=True,timeout=300)
   a.output.write_text(json.dumps(dict(workflows=workflows,source_sha256=fingerprint,optimized_diagnostics=a.optimized,renderer=a.renderer,source_manifest_sha256=manifest_fingerprint),indent=2)+'\n')
  for layout in ([] if a.group in ['sustained','cache','native','text','large'] else (['wide','compact','tiny'] if a.layout=='all' else [a.layout])):
   output=a.output.resolve()
   if a.layout=='all': output=output.with_stem(output.stem+'-'+layout)
   for group in (['all','details'] if a.group=='comprehensive' else [a.group]):
    destination=output.with_stem(output.stem+'-'+group) if a.group=='comprehensive' else output
    subprocess.run(['python3',str(root/'scripts/test-native-scroll.py'),'--binary',str(temp/'acw-scroll-dispatch'),'--input-kind','gpui-event','--layout',layout,'--group',group,'--frames',str(a.frames),'--output',str(destination)]+(['--large-font'] if a.large_font else [])+(['--light'] if a.light else []),cwd=root,check=True)
    evidence=json.loads(destination.read_text());evidence['source_sha256']=fingerprint;evidence['framework_visibility_only']=True;evidence['optimized_diagnostics']=a.optimized;evidence['renderer']=a.renderer;evidence['source_manifest_sha256']=manifest_fingerprint;destination.write_text(json.dumps(evidence,indent=2)+'\n')
 finally:
  assert (root/'Cargo.lock').read_bytes()==lock_before,'Repository lockfile changed'
  # Restore the ordinary native artifact after the isolated instrumented build.
  subprocess.run(['cargo','build','--offline','--locked','--workspace','--jobs','2'],cwd=root,check=True)
