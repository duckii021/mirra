"""Locate shared branding resources."""

import os
from typing import Optional
from mirra.core.paths import get_app_dir, get_bundle_dir


def _find_build_asset(filename: str) -> Optional[str]:
    for root in (get_app_dir(), get_bundle_dir()):
        candidate = os.path.join(root, "build_assets", filename)
        if os.path.isfile(candidate):
            return candidate
    return None
