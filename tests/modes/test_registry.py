import pytest
from mirra.modes import DEFAULT_MODE_ID, MODE_REGISTRY, get_mode
from mirra.modes.reaction import engine as reaction_engine
from mirra.modes.reaction.catalog import POSE_BY_ID, POSE_CATALOG


def test_mode_registry_and_reaction_catalog():
    assert DEFAULT_MODE_ID == "reaction"
    assert [m.id for m in MODE_REGISTRY] == ["reaction", "fog_mirror", "christmas_tree", "snowman"]
    spec = get_mode("reaction")
    assert spec.name == "Reaction"
    assert spec.assets_subdir == "reaction"
    assert spec.calibration_file == reaction_engine.CALIB_FILE

    with pytest.raises(KeyError):
        get_mode("nonexistent_mode")

    assert [p.id for p in POSE_CATALOG] == reaction_engine.POSES
    assert "".join(p.key for p in POSE_CATALOG) == reaction_engine.TEST_KEYS
    for pose in POSE_CATALOG:
        assert pose.title
        assert pose.how_to
        assert pose.id in POSE_BY_ID
