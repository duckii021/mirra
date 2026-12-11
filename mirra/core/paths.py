"""Shared paths helpers for Mirra."""
from pathlib import Path
import os
import sys


def get_app_dir() -> str:
    """Return writable directory next to the executable (or script root in dev)."""
    if getattr(sys, "frozen", False):
        return os.path.dirname(os.path.abspath(sys.executable))
    return str(Path(__file__).resolve().parents[2])


def get_bundle_dir() -> str:
    """Return read-only directory containing bundled PyInstaller resources."""
    if getattr(sys, "frozen", False):
        return getattr(sys, "_MEIPASS", get_app_dir())
    return str(Path(__file__).resolve().parents[2])


def resolve_dir(*parts: str) -> str:
    """Prefer folder next to executable so users can swap assets/models, else bundle dir."""
    app_candidate = os.path.join(get_app_dir(), *parts)
    if os.path.isdir(app_candidate):
        return app_candidate
    bundle_candidate = os.path.join(get_bundle_dir(), *parts)
    if os.path.isdir(bundle_candidate):
        return bundle_candidate
    return app_candidate


def resolve_mode_assets_dir(mode_id: str) -> str:
    """Return the per-mode assets folder (e.g. assets/reaction)."""
    return resolve_dir("assets", mode_id)
