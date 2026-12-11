from mirra.ui.mode_session import ModeSession


def test_stale_ack_does_not_revert_newer_values():
    state = ModeSession()
    state.begin('worker-1', {'density': .55})
    first = state.update({'density': .2})
    second = state.update({'density': .9})
    assert state.ack({'type': 'config_applied', 'session': 'worker-1', 'revision': second, 'config': {'density': .9}})
    assert not state.ack({'type': 'config_applied', 'session': 'worker-1', 'revision': first, 'config': {'density': .2}})
    assert state.applied == {'density': .9}


def test_old_session_and_held_commands_are_not_replayed():
    state = ModeSession()
    state.begin('old', {'density': .55})
    state.command('fog_hold', {'active': True})
    state.invalidate()
    state.begin('new', {'density': .55})
    assert not state.ack({'type': 'config_applied', 'session': 'old', 'revision': 100, 'config': {'density': 0}})
    assert state.take_commands() == []


def test_accepted_revision_is_retained_while_a_newer_change_is_pending():
    state = ModeSession()
    state.begin('worker', {'density': .55})
    first = state.update({'density': .2})
    state.update({'density': .9})
    assert state.ack({'type': 'config_applied', 'session': 'worker', 'revision': first, 'config': {'density': .2}})
    assert state.applied == {'density': .2}
    assert state.values == {'density': .9}
