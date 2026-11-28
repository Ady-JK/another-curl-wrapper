"""Foreground only the disposable probe process; never changes desktop settings."""
import hashlib
import os
from pathlib import Path
import subprocess
import sys
import uuid


def _mac_activator():
    root = Path(__file__).resolve().parents[1]
    source = root/'scripts/activate-probe.swift'
    fingerprint = hashlib.sha256(source.read_bytes()).hexdigest()[:16]
    directory = root/'target/native-probe'
    directory.mkdir(parents=True, exist_ok=True)
    binary = directory/f'activate-{fingerprint}'
    if not binary.exists():
        pending = directory/f'activate-{uuid.uuid4().hex}'
        try:
            subprocess.run(['swiftc', '-module-cache-path', str(directory/'modules'),
                            str(source), '-o', str(pending)], check=True,
                           capture_output=True, text=True, timeout=60)
            os.replace(pending, binary)
        finally:
            pending.unlink(missing_ok=True)
    return binary


def run_visible_probe(binary, script, data_directory, *, environment=None, timeout=90):
    """Wait for PID-scoped activation before allowing scripted model changes.

    macOS can keep agent-launched windows occluded despite an unlocked console.
    No accessibility grants or synthetic OS keyboard/mouse events are used.
    """
    directory = Path(data_directory)
    env = dict(os.environ, ACW_DATA_DIR=str(directory),
               ACW_DEBUG_NATIVE_FRAMES='1', ACW_DEBUG_SCRIPT=script)
    env.update(environment or {})
    env.pop("ACW_DEBUG_READY_FILE", None)
    command = [str(Path(binary).resolve())]
    if sys.platform != 'darwin':
        return subprocess.run(command, env=env, capture_output=True, text=True, timeout=timeout)
    activator = _mac_activator()
    ready = directory/'probe-host-ready'
    if ready.exists():
        raise ValueError('probe activation marker already exists')
    env['ACW_DEBUG_READY_FILE'] = str(ready)
    child = subprocess.Popen(command, env=env, stdout=subprocess.PIPE,
                             stderr=subprocess.PIPE, text=True)
    try:
        activation = subprocess.run([str(activator), str(child.pid)],
                                    capture_output=True, text=True, timeout=10)
        if activation.returncode or 'activation_requested true' not in activation.stdout:
            raise RuntimeError('Could not activate the disposable ACW window; keep the Mac awake and unlocked')
        ready.touch(exist_ok=False)
        stdout, stderr = child.communicate(timeout=timeout)
        return subprocess.CompletedProcess(command, child.returncode, stdout, stderr)
    finally:
        if child.poll() is None:
            child.kill()
            child.wait()
