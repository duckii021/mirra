import pytest

from mirra.modes.fog_mirror.protocol import decode_command


@pytest.mark.parametrize('name', ['clear', 'undo'])
def test_legacy_stop_and_structured_commands(name):
    assert decode_command('stop') == {'type': 'stop'}
    result = decode_command('{"type":"command","session":"one","request_id":"1","name":"%s","payload":{}}' % name)
    assert result['name'] == name


@pytest.mark.parametrize('line', ['{', '[]', '{"type":"command"}', '{"type":"configure","revision":true}',
    '{"type":"configure","session":"a","revision":1,"patch":{"density":NaN}}'])
def test_malformed_command_is_rejected(line):
    with pytest.raises(ValueError):
        decode_command(line)
