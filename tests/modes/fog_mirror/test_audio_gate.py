from mirra.modes.fog_mirror.audio import AudioSample, FogGate
from mirra.modes.fog_mirror.config import FogConfig
from mirra.modes.fog_mirror.tracking import MouthSample


def test_open_mouth_works_without_audio_and_writing_blocks_auto_fog():
    config = FogConfig()
    meter = AudioSample(0, 0, 0., False, 'No microphone')
    opened = MouthSample(.12, (.5, .5), 1.)
    closed = MouthSample(.0, (.5, .5), 1.)
    assert FogGate().update(meter, closed, False, 1., config) == 0
    gate = FogGate()
    gate.update(meter, opened, False, 1., config)
    assert gate.update(meter, opened, False, 1.08, config) > 0
    assert gate.update(meter, opened, True, 1.1, config) == 0
    assert gate.update(meter, None, False, 1.1, config) == 0
    assert gate.update(meter, opened, False, 2., config) == 0


def test_sound_alone_does_not_trigger_but_puckered_lips_do():
    gate = FogGate()
    closed = MouthSample(0, (.5, .5), 1.)
    assert gate.update(AudioSample(.2, .002, 1., True, ''), closed, False, 1., FogConfig()) == 0
    puckered = MouthSample(.01, (.5, .5), 1., pucker_score=.8)
    silent = AudioSample(0, 0, 1., False, '')
    gate.update(silent, puckered, False, 1., FogConfig())
    assert gate.update(silent, puckered, False, 1.08, FogConfig()) > 0
