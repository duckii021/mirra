"""Explicit mode registration; importing this module does not load GUI or detectors."""

from .base import ModeSpec
from .christmas_tree.mode import MODE as CHRISTMAS_TREE_MODE
from .reaction.mode import MODE as REACTION_MODE
from .fog_mirror.mode import MODE as FOG_MIRROR_MODE
from .snowman.mode import MODE as SNOWMAN_MODE

MODE_REGISTRY: tuple[ModeSpec, ...] = (REACTION_MODE, FOG_MIRROR_MODE, CHRISTMAS_TREE_MODE, SNOWMAN_MODE)

MODES_BY_ID: dict[str, ModeSpec] = {mode.id: mode for mode in MODE_REGISTRY}
DEFAULT_MODE_ID = MODE_REGISTRY[0].id


def get_mode(mode_id: str) -> ModeSpec:
    """Return ModeSpec by id, raising KeyError with a clear message if unknown."""
    if mode_id not in MODES_BY_ID:
        available = ", ".join(MODES_BY_ID)
        raise KeyError(f"Unknown mode '{mode_id}'. Available modes: {available}")
    return MODES_BY_ID[mode_id]
