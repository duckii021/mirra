"""Fog worker command decoding; legacy stop remains unchanged."""
import json

COMMANDS = {'fog_hold', 'clear', 'refill', 'undo', 'remeasure_noise', 'save_png', 'confirm_format'}


def decode_command(line: str) -> dict:
    if line == 'stop':
        return {'type': 'stop'}
    def invalid_constant(value):
        raise ValueError(f'Invalid number: {value}')
    data = json.loads(line, parse_constant=invalid_constant)
    if not isinstance(data, dict) or not isinstance(data.get('session'), str) or not data['session']:
        raise ValueError('Missing command session')
    if data.get('type') == 'configure':
        if type(data.get('revision')) is not int or data['revision'] < 0 or not isinstance(data.get('patch'), dict):
            raise ValueError('Invalid configuration revision or patch')
    elif data.get('type') == 'command':
        if data.get('name') not in COMMANDS or not isinstance(data.get('request_id'), str) or not isinstance(data.get('payload'), dict):
            raise ValueError('Invalid command or request identifier')
    else:
        raise ValueError('Unknown command type')
    return data
