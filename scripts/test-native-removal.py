#!/usr/bin/env python3
"""Confirm/cancel/undo, project Trash, restart and stale-load tests; temp data only."""
import json
import os
from pathlib import Path
import subprocess
import tempfile

binary = Path(__file__).resolve().parents[1] / 'target/debug' / ('acw.exe' if os.name == 'nt' else 'acw')
def run(root, script, *markers):
    result = subprocess.run([str(binary)], env=dict(os.environ, ACW_DATA_DIR=str(root), ACW_DEBUG_SCRIPT=script), capture_output=True, text=True, timeout=40)
    if result.returncode or any(m not in result.stderr for m in markers):
        print(result.stderr[-5000:]); raise SystemExit('Native removal workflow failed')
    print('\n'.join(line for line in result.stderr.splitlines() if line.startswith('ACW_')))
def check_secrets(root):
    for file in root.rglob('*.json'):
        data = file.read_text()
        assert 'fixture-secret-never-persist' not in data and 'fixture-environment-secret' not in data

with tempfile.TemporaryDirectory(prefix='acw-removal-') as directory:
    root = Path(directory)
    run(root, 'wait:250;pcreate:Removal;wait:450;pseed;wait:150;removalcheck;wait:250;trashactive;wait:200;quit', 'ACW_DELETE_CANCEL_CONFIRM_UNDO_OK', 'ACW_ACTIVE_PROJECT_TRASH_AND_OPEN_GUARD_OK')
    catalog = json.loads((root / 'projects.json').read_text())
    assert not catalog['projects'] and len(catalog['trashed_projects']) == 1
    identity = catalog['trashed_projects'][0]['id']
    workspace = root / 'projects' / identity / 'workspace.json'
    assert len(json.loads(workspace.read_text())['requests']) == 2
    check_secrets(root)
    run(root, 'wait:250;startupcheck;restoretrash;wait:150;pselect:0;wait:450;prestore;quit', 'ACW_STARTUP_FLAVOR_OK', 'ACW_PROJECT_RESTORE_OK', 'ACW_PROJECT_RESTART_REDACTION_OK')
    assert json.loads((root / 'projects.json').read_text())['projects'][0]['id'] == identity
    before = workspace.read_bytes()
    run(root, 'wait:250;trashpending;wait:450;trashpendingassert;quit', 'ACW_TRASH_DISCARDS_PENDING_PROJECT_LOAD_OK')
    assert workspace.read_bytes() == before
    run(root, 'wait:250;startupcheck;trashpendingassert;restoretrash;wait:150;pselect:0;wait:450;prestore;quit', 'ACW_TRASH_DISCARDS_PENDING_PROJECT_LOAD_OK', 'ACW_PROJECT_RESTART_REDACTION_OK')
    check_secrets(root)
    print('ACW_NATIVE_PROJECT_TRASH_ROUNDTRIP_OK')

with tempfile.TemporaryDirectory(prefix='acw-trash-isolation-') as directory:
    root = Path(directory)
    run(root, 'wait:250;pcreate:First;wait:450;pseed;wait:150;pcreate:Second;wait:450;pseed;wait:150;trashinactive;wait:200;quit', 'ACW_INACTIVE_PROJECT_TRASH_ISOLATION_OK')
    catalog = json.loads((root / 'projects.json').read_text())
    assert len(catalog['projects']) == 2 and not catalog['trashed_projects']
    check_secrets(root)
    print('ACW_NATIVE_TRASH_ISOLATION_OK')
