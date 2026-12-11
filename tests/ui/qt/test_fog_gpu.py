import numpy as np


def test_real_gpu_clear_frame_and_density_preserve_mask(qt_app):
    from mirra.modes.fog_mirror.config import FogConfig, validate_patch
    from mirra.modes.fog_mirror.renderer import FogRenderer
    renderer = FogRenderer((96, 64), FogConfig())
    frame = np.zeros((64, 96, 3), np.uint8)
    frame[:32, :, 2] = 255
    frame[32:, :, 1] = 255
    try:
        np.testing.assert_allclose(renderer.render(frame, 0.).image_bgr, frame, atol=1)
        renderer.configure(validate_patch(FogConfig(), {'density': 0}))
        clear = renderer.render(frame, 1.).image_bgr
        np.testing.assert_allclose(clear, frame, atol=1)
        renderer.configure(FogConfig())
        renderer.refill()
        fog = renderer.render(frame, 2.).image_bgr
        assert np.mean(np.abs(fog.astype(float) - frame)) > 10
        renderer.clear()
        np.testing.assert_allclose(renderer.render(frame, 3.).image_bgr, frame, atol=1)
    finally:
        renderer.close()
