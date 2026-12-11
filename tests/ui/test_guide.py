"""The inline guide stays readable and delegates scrolling to its workspace."""

import customtkinter as ctk
import pytest

from mirra.ui.app import MirraApp


@pytest.fixture
def app():
    window = MirraApp()
    try:
        window.update()
        yield window
    finally:
        window._on_close()


def test_guide_is_read_only_and_last_paragraph_remains_reachable_after_resize(app):
    guide = app.mode_views["reaction"].reaction_guide
    document = guide.document
    text = document.get("1.0", "end-1c")
    assert "calibration_reaction.json" in text
    assert "Xử lý sự cố" in text
    document.insert("1.0", "unexpected edit")
    assert document.get("1.0", "end-1c") == text
    for geometry in ("1020x680", "1500x950", "1160x790"):
        app.geometry(geometry)
        app.update()
        document.see("end")
        app.update()
        assert document.yview()[1] == 1.0
        assert document.dlineinfo("end-2c") is not None


def test_wheel_scrolls_text_in_place_and_preserves_content(app):
    view = app.mode_views["reaction"]
    document = view.reaction_guide.document
    before = document.get("1.0", "end-1c")
    document.yview_moveto(0.35)
    app.update()
    position = document.yview()[0]
    geometry = (document.winfo_rooty(), document.winfo_height())
    anchor = document.index("@20,200")
    anchor_y = document.dlineinfo(anchor)[1]
    document.event_generate("<MouseWheel>", delta=-120)
    app.update()
    assert document.yview()[0] > position
    assert document.dlineinfo(anchor)[1] == anchor_y - 40
    assert (document.winfo_rooty(), document.winfo_height()) == geometry
    assert document.get("1.0", "end-1c") == before
    position = document.yview()
    app.log_box._textbox.event_generate("<MouseWheel>", delta=-120)
    app.update()
    assert document.yview() == position
    dashboard, poses = view.reaction_seg.cget("values")
    view._switch_reaction_tab(poses)
    app.update()
    view._switch_reaction_tab(dashboard)
    app.update()
    assert document.yview() == position


def test_guide_reflows_after_dpi_change(app):
    guide = app.mode_views["reaction"].reaction_guide
    document = guide.document
    original = ctk.ScalingTracker.widget_scaling
    try:
        for scale in (0.5, 1.0):
            ctk.set_widget_scaling(scale)
            app.update()
            document.see("end")
            app.update()
            assert document.yview()[1] == 1.0
            assert document.dlineinfo("end-2c") is not None
    finally:
        ctk.set_widget_scaling(original)
        app.update()
