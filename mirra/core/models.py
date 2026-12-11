"""Shared models helpers for Mirra."""
import os
import urllib.request

from mirra.core.paths import get_app_dir, resolve_dir


def ensure_models(models: dict[str, str]) -> dict[str, str]:
    """Locate bundled/local MediaPipe .task models or download missing ones."""
    model_map = models
    mdir = resolve_dir("models")
    writable_mdir = os.path.join(get_app_dir(), "models")
    paths = {}
    for name, url in model_map.items():
        candidate = os.path.join(mdir, name)
        if os.path.exists(candidate):
            paths[name] = candidate
            continue
        os.makedirs(writable_mdir, exist_ok=True)
        path = os.path.join(writable_mdir, name)
        if not os.path.exists(path):
            print(f"Downloading {name} ...", flush=True)
            urllib.request.urlretrieve(url, path)
        paths[name] = path
    return paths
