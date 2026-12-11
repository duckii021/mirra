"""Small mode-independent state machine for live settings and command identifiers."""
import json
import uuid


class ModeSession:
    def __init__(self):
        self.invalidate()

    def begin(self, session: str, config: dict) -> None:
        self.invalidate()
        self.session = session
        self.values = dict(config)

    def update(self, patch: dict) -> int:
        self.values.update(patch)
        self.revision += 1
        return self.revision

    def configuration_line(self) -> str:
        return json.dumps({'type': 'configure', 'session': self.session,
                           'revision': self.revision, 'patch': self.values}, allow_nan=False)

    def ack(self, event: dict) -> bool:
        revision = event.get('revision')
        if (event.get('type') != 'config_applied' or event.get('session') != self.session
                or type(revision) is not int or not self.applied_revision < revision <= self.revision
                or not isinstance(event.get('config'), dict)):
            return False
        self.applied = dict(event['config'])
        self.applied_revision = revision
        return True

    def command(self, name: str, payload: dict) -> str:
        identifier = uuid.uuid4().hex
        self._commands.append({'type': 'command', 'session': self.session, 'request_id': identifier,
                               'name': name, 'payload': payload})
        return identifier

    def take_commands(self) -> list[dict]:
        result, self._commands = self._commands, []
        return result

    def invalidate(self) -> None:
        self.session = ''
        self.revision = 0
        self.applied_revision = -1
        self.values = {}
        self.applied = {}
        self._commands = []
