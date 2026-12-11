"""Reaction calibration."""
import json
import os
import time

import cv2
import mediapipe as mp

from mirra.core.camera import window_closed
from mirra.core.paths import get_app_dir
from mirra.modes.reaction.settings import (
    CALIB_FILE,
    CALIB_MIN_SAMPLES,
    CALIB_SECONDS,
    CALIB_VERSION,
    CALIB_WARMUP,
    GENERIC_MEAN,
    GENERIC_SIGMA,
    SIGMA_CEIL,
    SIGMA_FLOOR,
)
from mirra.modes.reaction.tracking import Face


def load_calibration_info(app_dir: str | None = None) -> dict:
    """Return calibration metadata dict for UI status display without altering file."""
    base_dir = app_dir or get_app_dir()
    path = os.path.join(base_dir, CALIB_FILE)
    base = Baseline.load(path)
    return {
        "calibrated": not base.generic,
        "made": base.made,
        "samples": base.samples,
        "path": path,
    }


class Baseline:
    """Your resting face: a mean and a wobble for every channel."""

    def __init__(self, mean=None, sigma=None, samples=0, made=None):
        self.mean = mean or {}
        self.sigma = sigma or {}
        self.samples = samples
        self.made = made
        self.generic = not self.mean

    def z(self, name, value):
        """How far above your neutral this channel is, in standard deviations."""
        if self.generic:
            return (value - GENERIC_MEAN.get(name, 0.02)) / GENERIC_SIGMA
        m = self.mean.get(name)
        if m is None:
            return (value - GENERIC_MEAN.get(name, 0.02)) / GENERIC_SIGMA
        return (value - m) / self.sigma.get(name, SIGMA_CEIL)

    @property
    def neutral_turn(self):
        return self.mean.get("turn_signed", 0.0) if not self.generic else 0.0

    def save(self, path):
        with open(path, "w", encoding="utf-8") as fh:
            json.dump(
                {
                    "version": CALIB_VERSION,
                    "made": self.made,
                    "samples": self.samples,
                    "mean": self.mean,
                    "sigma": self.sigma,
                },
                fh,
                indent=1,
                sort_keys=True,
            )

    @staticmethod
    def load(path):
        try:
            with open(path, encoding="utf-8") as fh:
                data = json.load(fh)
        except (OSError, ValueError):
            return Baseline()
        if data.get("version") != CALIB_VERSION or not data.get("mean"):
            return Baseline()
        return Baseline(data["mean"], data.get("sigma", {}), data.get("samples", 0), data.get("made"))


class Collector:
    """Running mean and standard deviation per channel, over the calibration window."""

    def __init__(self):
        self.n, self.s, self.ss = 0, {}, {}

    def add(self, face):
        self.n += 1
        for name, v in list(face.bs.items()) + [("turn_signed", face.turn_signed)]:
            self.s[name] = self.s.get(name, 0.0) + v
            self.ss[name] = self.ss.get(name, 0.0) + v * v

    def finish(self):
        mean, sigma = {}, {}
        for name, total in self.s.items():
            m = total / self.n
            var = max(self.ss[name] / self.n - m * m, 0.0)
            mean[name] = round(m, 5)
            sigma[name] = round(min(max(var ** 0.5, SIGMA_FLOOR), SIGMA_CEIL), 5)
        sigma["turn_signed"] = min(max(sigma.get("turn_signed", 0.02), 0.01), 0.10)
        return Baseline(mean, sigma, self.n, time.strftime("%Y-%m-%d %H:%M"))


def calibration_warnings(base):
    """Catch the two ways a calibration goes wrong: mid-expression, or fidgeting."""
    out = []
    if base.mean.get("jawOpen", 0) > 0.30:
        out.append("your mouth looks like it was open — don't talk during calibration")
    if max(base.mean.get("noseSneerLeft", 0), base.mean.get("noseSneerRight", 0)) > 0.15:
        out.append("your nose was scrunched — hold a bored face, not a reaction")
    if max(base.mean.get("browInnerUp", 0), base.mean.get("browOuterUpLeft", 0)) > 0.35:
        out.append("your eyebrows were up — relax them")
    pinned = sum(1 for _k, v in base.sigma.items() if v >= SIGMA_CEIL)
    if pinned > 12:
        out.append("you moved a lot — sit still and try again for a tighter baseline")
    return out


def run_calibration(cap, face_det, clock, args, W, H, window, stop_check=None):
    """Watch a bored face for CALIB_SECONDS and learn what its channels rest at."""
    print(
        f"\nCalibrating for {CALIB_SECONDS:.0f}s. Sit how you normally sit, look at the "
        "camera, hold a bored face.\nBlinking is fine. Don't talk, smile or raise your eyebrows.",
        flush=True,
    )
    col, start, seen_face = Collector(), time.monotonic(), 0
    while True:
        if stop_check is not None and stop_check():
            print("Calibration cancelled.", flush=True)
            return None
        elapsed = time.monotonic() - start
        if elapsed > CALIB_SECONDS:
            break
        ok, frame = cap.read()
        if not ok:
            break
        if frame.shape[0] != H or frame.shape[1] != W:
            frame = cv2.resize(frame, (W, H))
        if not args.no_flip:
            frame = cv2.flip(frame, 1)
        mp_img = mp.Image(image_format=mp.ImageFormat.SRGB, data=cv2.cvtColor(frame, cv2.COLOR_BGR2RGB))
        fr = face_det.detect_for_video(mp_img, clock.next())
        face = (
            Face(fr.face_landmarks[0], fr.face_blendshapes[0] if fr.face_blendshapes else None, W, H)
            if fr.face_landmarks
            else None
        )
        if face is not None:
            seen_face += 1
            if elapsed > CALIB_WARMUP and face.bs:
                col.add(face)
        draw_calibration(frame, elapsed, col.n, face)
        cv2.imshow(window, frame)
        if (cv2.waitKey(1) & 0xFF) == ord("q") or window_closed(window):
            print("Calibration cancelled.", flush=True)
            return None

    if col.n < CALIB_MIN_SAMPLES:
        print(
            f"Calibration failed: only {col.n} usable frames"
            f"{' — your face was never detected' if not seen_face else ''}.\n"
            "  - light your face from the front, sit head-and-shoulders in frame, and try again",
            flush=True,
        )
        return None
    base = col.finish()
    print(f"Calibrated on {base.samples} frames. Your neutral face:", flush=True)
    for name in ("jawOpen", "noseSneerLeft", "browDownLeft", "mouthFrownLeft", "eyeSquintLeft"):
        if name in base.mean:
            print(f"  {name:16s} {base.mean[name]:.3f} ± {base.sigma[name]:.3f}", flush=True)
    for w in calibration_warnings(base):
        print(f"  ! {w}", flush=True)
    return base


def draw_calibration(img, elapsed, samples, face):
    """Draw calibration progress banner and detected face box onto frame."""
    H, W = img.shape[:2]
    left = max(0.0, CALIB_SECONDS - elapsed)
    cv2.rectangle(img, (0, 0), (W, 96), (0, 0, 0), -1)
    cv2.putText(img, "CALIBRATING - hold a bored face", (16, 34), cv2.FONT_HERSHEY_SIMPLEX, 0.8, (255, 255, 255), 2)
    cv2.putText(
        img,
        f"{left:0.1f}s   {samples} frames" + ("" if face is not None else "   NO FACE"),
        (16, 64),
        cv2.FONT_HERSHEY_SIMPLEX,
        0.6,
        (255, 255, 255) if face is not None else (0, 140, 255),
        2,
    )
    done = int(W * min(elapsed / CALIB_SECONDS, 1.0))
    cv2.rectangle(img, (0, 84), (done, 96), (0, 220, 0), -1)
    if face is not None:
        x0, y0, x1, y1 = face.box
        cv2.rectangle(img, (x0, y0), (x1, y1), (0, 220, 0), 1)
