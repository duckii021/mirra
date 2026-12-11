"""GUI routing must stay lazy and leave camera CLI arguments intact."""

import sys
from types import SimpleNamespace

from mirra import app as launcher


def test_default_gui_uses_qt(monkeypatch):
    calls = []
    monkeypatch.setitem(sys.modules, "mirra.ui.qt.app", SimpleNamespace(run_gui=lambda initial_mode: calls.append(("qt", initial_mode))))
    launcher.main(["--mode", "reaction"])
    assert calls == [("qt", "reaction")]
    import pytest
    with pytest.raises(SystemExit):
        launcher.main(["--ui", "tk"])


def test_worker_dispatch_consumes_ui_flag_without_loading_a_gui(monkeypatch):
    calls = []
    monkeypatch.setattr(launcher, "get_mode", lambda name: SimpleNamespace(run_cli=lambda args: calls.append((name, args))))
    launcher.main(["--ui", "qt", "--mode", "reaction", "--worker", "--camera", "999"])
    assert calls == [("reaction", ["--worker", "--camera", "999"])]
