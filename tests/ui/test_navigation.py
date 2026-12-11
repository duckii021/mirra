"""Navigation keeps inactive pages out of layout and preserves cached content."""

import pytest

from mirra.modes import ModeSpec
from mirra.ui.app import MirraApp
from mirra.ui.views import ModeView


@pytest.fixture
def app():
    window = MirraApp()
    window.update()
    try:
        yield window
    finally:
        window._on_close()


def test_mode_views_are_created_once_on_first_visit():
    created = []

    class TestView(ModeView):
        def set_running(self, running, action):
            self.running_state = (running, action)

        def set_status(self, text, color):
            self.status_text = text

    def factory(mode_id):
        def create(parent, controller):
            created.append(mode_id)
            return TestView(parent, fg_color="transparent")
        return create

    modes = tuple(
        ModeSpec(mode_id, mode_id, "Test", False, None, None, lambda argv: None,
                 create_view=factory(mode_id))
        for mode_id in ("first", "second")
    )
    window = MirraApp(mode_specs=modes)
    try:
        window.update()
        assert created == ["first"]
        assert "guide" not in window.mode_views
        first = window.mode_views["first"]
        window._select_nav("second")
        window.update()
        second = window.mode_views["second"]
        assert not first.winfo_ismapped() and second.winfo_ismapped()
        window._select_nav("first")
        window._select_nav("second")
        assert window.mode_views["second"] is second
        assert created == ["first", "second"]
        window._select_nav("first")
        window.update()
        assert not second.winfo_ismapped()
        assert first.winfo_ismapped()
        assert set(window.sidebar_buttons) == {"first", "second"}
        with pytest.raises(KeyError):
            window._select_nav("guide")
        assert window.active_nav == "first"
    finally:
        window._on_close()


def test_hidden_reaction_page_stays_unmapped_on_resize(app):
    view = app.mode_views["reaction"]
    dashboard, poses = view.reaction_seg.cget("values")
    assert view.reaction_dash_frame.winfo_ismapped()
    assert not view.reaction_poses_frame.winfo_ismapped()
    app.geometry("1280x850")
    app.update()
    assert not view.reaction_poses_frame.winfo_ismapped()

    view._switch_reaction_tab(poses)
    app.update()
    assert view.reaction_poses_frame.winfo_ismapped()
    assert not view.reaction_dash_frame.winfo_ismapped()
    view._switch_reaction_tab(dashboard)
    app.update()
    assert not view.reaction_poses_frame.winfo_ismapped()
    view._switch_reaction_tab(poses)
    app.update()
    assert view.reaction_poses_frame.winfo_ismapped()
    assert not view.reaction_dash_frame.winfo_ismapped()


def test_tab_switch_keeps_log_geometry_and_reuses_cards_and_images(app):
    view = app.mode_views["reaction"]
    dashboard, poses = view.reaction_seg.cget("values")
    before = (app.shared_panel.winfo_y(), app.log_box.winfo_height())
    view._switch_reaction_tab(poses)
    app.update()
    assert (app.shared_panel.winfo_y(), app.log_box.winfo_height()) == before
    cards = tuple(view.poses_scroll.winfo_children())
    images = dict(view.pose_thumbnails)

    view.search_var.set("no-matching-pose")
    app.update()
    assert all(card.winfo_exists() for card in cards)
    view.search_var.set("")
    view._switch_reaction_tab(dashboard)
    view._switch_reaction_tab(poses)
    app.update()
    assert all(card.winfo_exists() and card.winfo_ismapped() for card in cards)
    assert all(view.pose_thumbnails[key] is image for key, image in images.items())
    assert (app.shared_panel.winfo_y(), app.log_box.winfo_height()) == before

    view._reload_pose_thumbnails()
    assert all(card.winfo_exists() for card in cards)


def test_expression_buttons_reflect_worker_started_before_first_visit(app):
    view = app.mode_views["reaction"]
    poses = view.reaction_seg.cget("values")[1]
    view.set_running(True, "preview")
    view._switch_reaction_tab(poses)
    app.update()
    assert len(view.pose_test_buttons) == 14
    assert all(button.cget("state") == "normal" for button in view.pose_test_buttons)
    view.set_running(False, None)
    assert all(button.cget("state") == "disabled" for button in view.pose_test_buttons)


def test_minimum_window_keeps_actions_and_hardware_visible(app):
    app.geometry("1020x680")
    app.update()
    view = app.mode_views["reaction"]
    page_bottom = view.winfo_rooty() + view.winfo_height()
    for button in (view.btn_calibrate, view.btn_preview, view.btn_vcam):
        assert button.winfo_rooty() + button.winfo_height() <= page_bottom
        assert button.winfo_rootx() >= view.winfo_rootx()
        assert button.winfo_rootx() + button.winfo_width() <= view.winfo_rootx() + view.winfo_width()
    assert app.camera_menu.winfo_rooty() + app.camera_menu.winfo_height() <= app.winfo_rooty() + app.winfo_height()


def test_mainloop_reveals_the_prepared_window_without_prior_update():
    window = MirraApp()
    states = []

    def inspect_startup():
        states.append((window.state(), window.winfo_ismapped()))
        window.quit()

    try:
        # Production enters mainloop directly; calling update here would mask CTk's startup lifecycle.
        window.after(80, inspect_startup)
        window.mainloop()
        assert states and states[0][0] != "withdrawn" and states[0][1]
    finally:
        window._on_close()
