"""Optional, temporary Metal observation and timestamp analysis; no package installs.

Apple defines presentedTime=0 as not presented/dropped. A presented handler is
invoked after presentation. Scene identities distinguish new content from idle
resubmission. Source: https://developer.apple.com/documentation/metal/mtldrawable
"""
import math


def _number(value, name, minimum=0):
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        raise ValueError(f'{name} must be numeric')
    if not math.isfinite(value) or value < minimum:
        raise ValueError(f'{name} is invalid')
    return value


def summarize_presentations(phases, blocks, *, trim_ms=200, target_hz=120,
                            min_frames=20):
    """Summarize each phase separately; never combine different Metal layers."""
    _number(trim_ms, 'trim_ms')
    _number(target_hz, 'target_hz', .01)
    points = []
    for block in blocks:
        for point in block:
            for key in ['layer', 'scene_revision']:
                value = point.get(key)
                minimum = 1 if key == 'layer' else 0
                if isinstance(value, bool) or not isinstance(value, int) or value < minimum:
                    raise ValueError(f'{key} is invalid')
            _number(point.get('callback_unix_ms'), 'callback_unix_ms')
            _number(point.get('presented_seconds'), 'presented_seconds')
            points.append(point)
    result = []
    for phase in phases:
        start = _number(phase.get('phase_start_unix_ms'), 'phase_start_unix_ms')
        end = _number(phase.get('phase_end_unix_ms'), 'phase_end_unix_ms')
        if end <= start:
            raise ValueError('phase ends before it starts')
        rows = [p for p in points if start+trim_ms <= p['callback_unix_ms'] <= end-trim_ms]
        layers = sorted({p['layer'] for p in rows})
        counts = {layer: sum(p['layer'] == layer and p['presented_seconds'] > 0
                             for p in rows) for layer in layers}
        selected = max(layers, key=lambda layer: (counts[layer], -layer)) if layers else None
        rows = [p for p in rows if p['layer'] == selected]
        unique = {}
        for point in rows:
            when = point['presented_seconds']
            if when > 0:
                # Two callbacks at the same presentation time are one display slot.
                unique[when] = max(unique.get(when, 0), point['scene_revision'])
        times = sorted(unique)
        summary = dict(region=phase.get('region'), selected_layer=selected,
                       layers_observed=layers, trim_ms=trim_ms, target_hz=target_hz,
                       presented_frames=len(times), valid=False, target_met=False,
                       presented_fps=None, scene_update_fps=None,
                       zero_time_callbacks=sum(p['presented_seconds'] == 0 for p in rows),
                       duplicate_present_times=sum(p['presented_seconds'] > 0 for p in rows)-len(times))
        if len(times) < min_frames:
            summary['reason'] = 'insufficient on-screen presentations'
        else:
            gaps = sorted((b-a)*1000 for a, b in zip(times, times[1:]))
            quantile = lambda p: gaps[max(0, math.ceil(len(gaps)*p)-1)]
            scenes = {}
            for when in times:
                scenes.setdefault(unique[when], when)
            fps = (len(times)-1)/(times[-1]-times[0])
            # Use the entire presentation span, including an idle tail. Measuring
            # only between new scenes would let a brief burst masquerade as
            # sustained updates while old content kept being resubmitted.
            scene_fps = (len(scenes)-1)/(times[-1]-times[0])
            missed = sum(gap > 1.5*1000/target_hz for gap in gaps)
            summary.update(valid=True, presented_fps=fps, scene_update_fps=scene_fps,
                           distinct_scenes=len(scenes), interval_p50_ms=quantile(.5),
                           interval_p95_ms=quantile(.95), interval_p99_ms=quantile(.99),
                           max_interval_ms=max(gaps), missed_refresh_intervals=missed,
                           target_met=(fps >= target_hz*.999 and scene_fps >= target_hz*.999
                                       and missed == 0 and summary['zero_time_callbacks'] == 0))
        result.append(summary)
    return result


def instrument_gpui(temporary_root):
    """Add bounded observers only to the caller's temporary GPUI/app copies.

    No renderer scheduling, synchronization, shaders or buffer policy changes.
    Registry sources and the shipping dependency are never edited.
    """
    gpui = temporary_root/'gpui'
    source = temporary_root/'src'
    library = gpui/'src/gpui.rs'
    library.write_text(library.read_text()+'''
/// Bounded presentation samples for an isolated ACW diagnostic only.
#[doc(hidden)]
pub static __ACW_PRESENTED: std::sync::Mutex<Vec<(usize,f64,f64,u64)>> = std::sync::Mutex::new(Vec::new());
/// Scene identity for an isolated ACW diagnostic only.
#[doc(hidden)]
pub static __ACW_SCENE_REVISION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
''')
    window = gpui/'src/window.rs'
    code = window.read_text()
    anchor = '        self.needs_present.set(true);'
    assert code.count(anchor) == 1, 'Review GPUI scene observer hook'
    window.write_text(code.replace(anchor, '''        crate::__ACW_SCENE_REVISION.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
'''+anchor))
    renderer = gpui/'src/platform/mac/metal_renderer.rs'
    code = renderer.read_text()
    anchor = '                    command_buffer.add_completed_handler(&block);'
    assert code.count(anchor) == 1, 'Review GPUI Metal observer hook'
    renderer.write_text(code.replace(anchor, anchor+'''
                    let layer_identity = self.layer.as_ptr() as usize;
                    let scene_revision = crate::__ACW_SCENE_REVISION.load(std::sync::atomic::Ordering::Relaxed);
                    let presented = ConcreteBlock::new(move |drawable: &metal::DrawableRef| {
                        let wall = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64()*1000.;
                        if let Ok(mut samples) = crate::__ACW_PRESENTED.lock() {
                            if samples.len()<8192 {samples.push((layer_identity,wall,drawable.presented_time(),scene_revision));}
                        }
                    }).copy();
                    drawable.add_presented_handler(&presented);
'''))
    script = source/'app/debug_script.rs'
    code = script.read_text()
    anchor = '        match name {'
    assert code.count(anchor) == 1, 'Review diagnostic dump hook'
    script.write_text(code.replace(anchor, anchor+'''
            "gpupresentreport" => {
                let samples = gpui::__ACW_PRESENTED.lock().unwrap().clone();
                let mut layers = Vec::new();
                let samples=samples.into_iter().map(|(key,wall,shown,scene)| {
                    let id=if let Some(id)=layers.iter().position(|old|*old==key) {id+1} else {layers.push(key);layers.len()};
                    serde_json::json!({"layer":id,"callback_unix_ms":wall,"presented_seconds":shown,"scene_revision":scene})
                }).collect::<Vec<_>>();
                eprintln!("ACW_GPU_PRESENT {}",serde_json::json!(samples));
            }
'''))
