from pathlib import Path


def test_benchmark_uses_renderer_timestamps_for_frame_jitter(monkeypatch):
    monkeypatch.syspath_prepend(str(Path(__file__).resolve().parents[1] / "tools"))
    from benchmark_modes import summarize

    rows = [
        dict(metric="render", stamp=100, timeline=1.050, ms=11.0),
        dict(metric="render", stamp=100, timeline=1.000, ms=8.0),
        dict(metric="render", stamp=100, timeline=1.020, ms=9.0),
        dict(metric="unique", stamp=100, timeline=1.020, ms=None),
    ]
    report = summarize(rows, 2)
    assert report["render"]["per_second"] == 1.5
    assert 24.9 < report["render"]["interval_ms"]["p50"] < 25.1
    assert report["render"]["cost_ms"]["p95"] == 11
    assert report["unique"]["cost_ms"]["p95"] is None
