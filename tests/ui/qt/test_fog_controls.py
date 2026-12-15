from dataclasses import replace
import json
import sys
import time

from mirra.modes import get_mode


def spin(app, condition, timeout=5):
    deadline = time.monotonic() + timeout
    while time.monotonic() < deadline:
        app.processEvents()
        if condition(): return True
        time.sleep(.005)
    return False


def test_real_worker_handshake_updates_and_saves_controls(qt_app, monkeypatch, tmp_path):
    from mirra.ui.qt import bridge
    from mirra.ui.qt.app import create_engine
    mode = get_mode('fog_mirror')
    factory = mode.load_config_spec
    mode = replace(mode, native_worker=None, load_config_spec=lambda: factory(tmp_path))
    script = tmp_path / 'worker.py'
    script.write_text('''import json,sys
print('@@EVENT:'+json.dumps({'type':'worker_ready','session':'test-worker'}),flush=True)
for line in sys.stdin:
 if line.strip()=='stop': break
 data=json.loads(line)
 if data['type']=='configure':
  print('@@EVENT:'+json.dumps({'type':'config_applied','session':'test-worker','revision':data['revision'],'config':data['patch']}),flush=True)
  print('@@EVENT:'+json.dumps({'type':'running_preview'}),flush=True)
  print('@@EVENT:'+json.dumps({'type':'telemetry','session':'test-worker','canUndo':True}),flush=True)
 elif data.get('name')=='undo':
  print('@@EVENT:'+json.dumps({'type':'telemetry','session':'test-worker','canUndo':False}),flush=True)
''', encoding='utf-8')
    monkeypatch.setattr(bridge, 'build_worker_cmd', lambda *args: [sys.executable, '-u', str(script)])
    controller = bridge.QtController(mode_specs=(mode,), initial_mode='fog_mirror')
    engine = create_engine(controller)
    window = engine.rootObjects()[0]
    try:
        controller.startAction('preview')
        assert spin(qt_app, lambda: controller.controls.appliedValues.get('density') == .55)
        controller.controls.update({'density': .8, 'fog_delay_ms': 420, 'draw_enabled': False})
        assert spin(qt_app, lambda: controller.controls.appliedValues.get('density') == .8)
        assert spin(qt_app, lambda: (tmp_path / 'fog_mirror_config.json').exists())
        saved = json.loads((tmp_path / 'fog_mirror_config.json').read_text(encoding='utf-8'))
        assert saved['config']['density'] == .8
        assert saved['config']['fog_delay_ms'] == 420
        assert saved['config']['draw_enabled'] is False
        from PySide6.QtCore import QMetaObject
        from mirra.modes.fog_mirror.config import FogConfig
        def items(item):
            yield item
            for child in item.childItems():
                yield from items(child)
        undo = next(i for i in items(window.contentItem()) if i.objectName() == 'fogUndoButton')
        assert spin(qt_app, undo.isEnabled)
        assert QMetaObject.invokeMethod(undo, 'clicked')
        assert spin(qt_app, lambda: not undo.isEnabled())
        reset = next(i for i in items(window.contentItem()) if i.objectName() == 'fogResetButton')
        assert QMetaObject.invokeMethod(reset, 'clicked')
        defaults = FogConfig().to_dict()
        assert spin(qt_app, lambda: controller.controls.appliedValues == defaults)
        assert spin(qt_app, lambda: json.loads((tmp_path / 'fog_mirror_config.json').read_text(encoding='utf-8'))['config'] == defaults)
        assert controller.process.processId() > 0
        controller.stop()
        assert spin(qt_app, lambda: not controller.running)
        controller.controls.update({'density': .9, 'pucker_threshold': .7})
        assert QMetaObject.invokeMethod(reset, 'clicked')
        controller.controls.flush()
        assert controller.controls.values == defaults
        assert json.loads((tmp_path / 'fog_mirror_config.json').read_text(encoding='utf-8'))['config'] == defaults
    finally:
        window.close()
        controller.shutdown()
        engine.deleteLater()
