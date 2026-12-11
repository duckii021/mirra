"""Generic live settings adapter; mode callbacks supply validation and persistence."""
from PySide6.QtCore import QObject, Property, QTimer, Signal, Slot
from mirra.ui.mode_session import ModeSession


class ModeControls(QObject):
    changed = Signal()
    errorRaised = Signal(str)

    def __init__(self, owner):
        super().__init__(owner)
        self.owner = owner
        self.session = ModeSession()
        self._spec = None
        self._values = {}
        self._applied = {}
        self._telemetry = {}
        self._error = ''
        self._saving = False
        self._dirty = False
        self._ready = False
        self._patch_timer = QTimer(self)
        self._patch_timer.setSingleShot(True)
        self._patch_timer.setInterval(40)
        self._patch_timer.timeout.connect(self._send_config)
        self._save_timer = QTimer(self)
        self._save_timer.setSingleShot(True)
        self._save_timer.setInterval(500)
        self._save_timer.timeout.connect(self.flush)
        owner.stateChanged.connect(self.changed)

    def set_spec(self, factory) -> None:
        self.flush()
        self.worker_finished()
        self._spec = factory() if factory else None
        self._values = dict(self._spec['values']) if self._spec else {}
        self._applied = dict(self._values)
        self._error = self._spec.get('error', '') if self._spec else ''
        self._telemetry = {}
        self.changed.emit()

    @Property('QVariantMap', notify=changed)
    def values(self): return self._values

    @Property('QVariantMap', notify=changed)
    def appliedValues(self): return self._applied

    @Property('QVariantMap', notify=changed)
    def telemetry(self): return self._telemetry

    @Property(str, notify=changed)
    def error(self): return self._error

    @Property(bool, notify=changed)
    def running(self): return self.owner.running

    @Property(bool, notify=changed)
    def ready(self): return self.owner.running and self._ready

    def mark_ready(self) -> None:
        self._ready = True
        self.changed.emit()

    @Property(bool, notify=changed)
    def saving(self): return self._saving

    @Slot('QVariantMap')
    def update(self, patch: dict) -> None:
        if not self._spec: return
        try:
            values = self._spec['validate'](self._values, dict(patch))
        except (ValueError, TypeError) as error:
            self._error = str(error)
            self.changed.emit()
            return
        self._values = values
        self._error = ''
        if self.running:
            if self.session.session:
                self.session.update(patch)
                self._patch_timer.start()
        else:
            self._applied = dict(values)
            self._schedule_save()
        self.changed.emit()

    @Slot()
    def flushUpdates(self) -> None:
        self._patch_timer.stop()
        self._send_config()

    def _send_config(self):
        if self.session.session and self.running:
            self.owner.sendCommand(self.session.configuration_line())

    @Slot(str, 'QVariantMap')
    def command(self, name: str, payload: dict) -> None:
        if name == 'reset_settings' and self._spec:
            if self._spec.get('reset'): self._spec['reset']()
            self.update(self._spec['defaults'])
            return
        if not self.running or not self.session.session: return
        self.session.command(name, dict(payload))
        import json
        for command in self.session.take_commands():
            self.owner.sendCommand(json.dumps(command, allow_nan=False))

    def handle_event(self, event: dict) -> bool:
        kind = event.get('type')
        if kind == 'worker_ready' and self._spec:
            self.session.begin(event['session'], self._values)
            self._telemetry.update(microphones=event.get('microphones', []))
            self._send_config()
        elif event.get('session') == self.session.session and self.session.session:
            if kind == 'config_applied' and self.session.ack(event):
                self._applied = dict(self.session.applied)
                self._schedule_save()
            elif kind == 'telemetry':
                self._telemetry.update(event)
            elif kind == 'command_error':
                self._error = str(event.get('message', 'Không áp dụng được thao tác.'))
                if event.get('revision') == self.session.revision:
                    self._values = dict(self._applied)
                    self.session.values = dict(self._values)
                self.errorRaised.emit(self._error)
            elif kind == 'command_done':
                if event.get('path'):
                    self.owner._log('Đã lưu PNG: ' + event['path'])
            else:
                return False
        else:
            return False
        self.changed.emit()
        return True

    def _schedule_save(self):
        self._dirty = self._saving = True
        self._save_timer.start()

    @Slot()
    def flush(self) -> None:
        self._save_timer.stop()
        if self._spec and self._dirty:
            try:
                self._spec['save'](self._applied)
                self._dirty = False
            except OSError as error:
                self._error = 'Chưa lưu được cấu hình: ' + str(error)
                self.owner._log(self._error)
            self._saving = False
            self.changed.emit()

    def worker_finished(self) -> None:
        self._patch_timer.stop()
        self._ready = False
        self.session.invalidate()
        self.flush()
        self.changed.emit()
