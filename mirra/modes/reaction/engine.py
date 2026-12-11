"""Reaction engine."""
import argparse
import os
import queue
import sys
import time

from mediapipe.tasks import python as mp_tasks
from mediapipe.tasks.python import vision
import cv2
import mediapipe as mp
import numpy as np

from mirra.core.camera import open_camera, window_closed
from mirra.core.ipc import configure_stdio_utf8, emit, start_stdin_listener
from mirra.core.models import ensure_models
from mirra.core.paths import get_app_dir
from mirra.core.timing import Clock
from mirra.modes.reaction.assets import load_asset, overlay
from mirra.modes.reaction.calibration import Baseline, run_calibration
from mirra.modes.reaction.settings import (
    ARM,
    CALIB_FILE,
    FACE_SCALE,
    FLOOR,
    HOLD_FRAMES,
    MODEL_URLS,
    POSES,
    T,
    TEST_KEYS,
    WINDOW_TITLE,
    Z,
    Z_CAP,
)
from mirra.modes.reaction.tracking import (
    Body,
    Face,
    Hand,
    Motion,
    build_detectors,
    dist,
    preflight,
    tongue_score,
)


def measure(face, base):
    """Every expression channel, raw and in sigma above your own neutral."""
    zpair = lambda n: (base.z(n + "Left", face.b(n + "Left")) + base.z(n + "Right", face.b(n + "Right"))) / 2
    pair = lambda n: (face.b(n + "Left") + face.b(n + "Right")) / 2
    m = {
        "jaw": face.b("jawOpen"),
        "z_jaw": base.z("jawOpen", face.b("jawOpen")),
        "sneer": pair("noseSneer"),
        "z_sneer": zpair("noseSneer"),
        "z_brow": zpair("browDown"),
        "z_frown": zpair("mouthFrown"),
        "z_lip": zpair("mouthUpperUp"),
        "squint": max(pair("eyeSquint"), pair("eyeBlink")),
        "z_squint": max(zpair("eyeSquint"), zpair("eyeBlink")),
        "turn": abs(face.turn_signed - base.neutral_turn),
    }
    cap = lambda v: min(v, Z_CAP)
    m["z_disgust"] = 2 * cap(m["z_sneer"]) + cap(m["z_brow"]) + cap(m["z_frown"]) + cap(m["z_lip"])
    return m


def over(key, m, zkey, rawkey):
    """Sigma above your neutral AND a raw floor, so a tiny sigma can't become a hair trigger."""
    return m[zkey] >= Z[key] and m[rawkey] >= FLOOR[key]


def decide(face, hands, body, tongue, gesture, m):
    """Return (pose or None, debug dict)."""
    d = {"hands": len(hands)}
    if face is None:
        gone = not hands and (body is None or not body.seen)
        return ("spin" if gone else None), d

    fw = face.w
    near = lambda a, b, k: dist(a, b) < k * fw
    elbows_up = bool(body and body.elbows_up)
    d.update(m, gesture=gesture, tongue=tongue, elbows_up=elbows_up)
    screaming = over("scream_jaw", m, "z_jaw", "jaw")

    if len(hands) >= 2:
        a, b = hands[0], hands[1]
        for top, under in ((a, b), (b, a)):
            if top.horizontal and under.vertical and top.palm[1] < under.palm[1] and near(under.middle, top.palm, 0.6):
                return "time_out", d
        if near(a.index, b.index, 0.3) and near(a.thumb, b.thumb, 0.3) and (a.index[1] + b.index[1]) < (a.thumb[1] + b.thumb[1]):
            return "heart", d
        if near(a.palm, face.mouth, 0.6) and near(b.palm, face.mouth, 0.6):
            return "cover_nose", d
        on_head = lambda h: (
            h.palm[1] < face.eye_y
            and abs(h.palm[0] - face.nose[0]) < 1.1 * fw
            and h.palm[1] > face.top[1] - 0.8 * face.h
        )
        if on_head(a) and on_head(b) and screaming:
            return "crashing_out", d

    near_head = lambda h: abs(h.palm[0] - face.nose[0]) < 1.3 * fw and h.palm[1] < face.eye_y + 0.3 * face.h
    if elbows_up and all(near_head(h) for h in hands):
        return ("crashing_out" if screaming else "dance"), d

    for h in hands:
        if near(h.thumb, face.nose, 0.35) and near(h.index, face.nose, 0.35) and near(h.thumb, h.index, 0.3):
            return "nose_closed", d
        if near(h.index, face.mouth, 0.22) and not near(h.palm, face.mouth, 0.3):
            return "flirty", d
        if h.open and h.palm[1] < face.nose[1] and abs(h.palm[0] - face.nose[0]) > 0.8 * fw:
            return "hand_up", d

    if tongue > T["tongue"]:
        return "tongue_out", d
    if over("jaw_open", m, "z_jaw", "jaw"):
        return "open_mouth", d
    if over("sneer", m, "z_sneer", "sneer") or m["z_disgust"] >= Z["disgust"]:
        return "disgusted", d
    if hands and gesture > T["gesture"]:
        return "talking_to_wall", d
    if m["turn"] > T["head_turn"] and over("squint", m, "z_squint", "squint"):
        return "suspicious", d
    return None, d


def _draw_hud_text(img, text, origin, color):
    """Outline the rendered mask, so font-weight changes cannot shift glyphs."""
    font, scale, padding = cv2.FONT_HERSHEY_SIMPLEX, 0.55, 2
    (width, height), baseline = cv2.getTextSize(text, font, scale, 1)
    mask = np.zeros((height + baseline + 2 * padding, width + 2 * padding), np.uint8)
    cv2.putText(mask, text, (padding, height + padding), font, scale, 255, 1, cv2.LINE_AA)
    outline = cv2.dilate(mask, np.ones((3, 3), np.uint8))

    left, top = origin[0] - padding, origin[1] - height - padding
    frame_height, frame_width = img.shape[:2]
    x0, y0 = max(left, 0), max(top, 0)
    x1, y1 = min(left + mask.shape[1], frame_width), min(top + mask.shape[0], frame_height)
    if x0 >= x1 or y0 >= y1:
        return
    crop = np.s_[y0 - top:y1 - top, x0 - left:x1 - left]
    alpha = mask[crop][..., None].astype(np.float32) / 255.0
    border_alpha = outline[crop][..., None].astype(np.float32) / 255.0
    roi = img[y0:y1, x0:x1].astype(np.float32)
    roi *= 1.0 - border_alpha
    img[y0:y1, x0:x1] = (roi * (1.0 - alpha) + np.asarray(color, np.float32) * alpha).astype(np.uint8)


def draw_hud(img, shown, raw, d, face, hands, body, base):
    """Draw landmark diagnostics and sigma values onto preview copy (never sent to vcam)."""
    if face:
        x0, y0, x1, y1 = face.box
        cv2.rectangle(img, (x0, y0), (x1, y1), (0, 255, 0), 1)
    for h in hands:
        cv2.circle(img, (int(h.palm[0]), int(h.palm[1])), 6, (0, 200, 255), -1)
    if body and body.seen:
        for pt in np.vstack([body.shoulders, body.elbows]):
            cv2.circle(img, (int(pt[0]), int(pt[1])), 6, (255, 120, 0), -1)
    g = d.get
    lines = [
        (
            f"showing: {shown or '-'}   raw: {raw or '-'}   hands: {g('hands', 0)}"
            f"   elbows up: {'Y' if g('elbows_up') else 'n'}",
            (0, 255, 0),
        ),
        (
            f"jaw {g('jaw', 0):.2f} = {g('z_jaw', 0):+.1f}s/{Z['jaw_open']:.0f}   "
            f"squint {g('squint', 0):.2f} = {g('z_squint', 0):+.1f}s/{Z['squint']:.0f}   "
            f"tongue {g('tongue', 0):.2f}   turn {g('turn', 0):.2f}   gesture {g('gesture', 0):.3f}",
            (0, 255, 0),
        ),
        (
            f"disgust {g('z_disgust', 0):+.1f}s/{Z['disgust']:.0f} = 2x sneer {g('z_sneer', 0):+.1f} "
            f"+ brow {g('z_brow', 0):+.1f} + frown {g('z_frown', 0):+.1f} + lip {g('z_lip', 0):+.1f}",
            (0, 255, 0),
        ),
        (
            (
                "NOT CALIBRATED - generic baseline, everything is harder to trigger. press 'c'"
                if base.generic
                else f"calibrated {base.made} on {base.samples} frames   (s = sigma above your neutral)"
            ),
            (0, 140, 255) if base.generic else (200, 200, 200),
        ),
        ("keys: q quit  d hud  c recalibrate  1-9 0 - = [ ] test poses", (0, 255, 0)),
    ]
    for i, (t, colour) in enumerate(lines):
        y = 24 + 22 * i
        _draw_hud_text(img, t, (10, y), colour)


def _recalibrate_live(cap, face_det, clock, args, W, H, window, stop_check, calib_path, base):
    """Run live 7s calibration, save file if successful, and return updated Baseline."""
    emit(args.worker, "calibrating")
    new = run_calibration(cap, face_det, clock, args, W, H, window, stop_check=stop_check)
    if new is not None:
        new.save(calib_path)
        print(f"Saved {CALIB_FILE}.", flush=True)
        emit(args.worker, "calibrated", made=new.made, samples=new.samples, path=calib_path)
        return new
    return base


def main(argv: list[str] | None = None):
    """Entry point for Mirra Reaction mode (CLI and GUI worker)."""
    ap = argparse.ArgumentParser(prog="mirra --mode reaction")
    ap.add_argument("--camera", type=int, default=0, help="webcam index (try 1 if 0 is your iPhone)")
    ap.add_argument("--calibrate", action="store_true", help="learn your neutral face, save it, and exit")
    ap.add_argument("--no-calibration", action="store_true", help=f"ignore {CALIB_FILE}; use the generic baseline")
    ap.add_argument("--no-vcam", action="store_true", help="preview only; don't start the virtual camera")
    ap.add_argument("--skip-check", action="store_true", help="skip the MediaPipe startup check")
    ap.add_argument("--size", default="1280x720", help="capture size, e.g. 1280x720 or 640x480 (lower = faster)")
    ap.add_argument("--no-flip", action="store_true", help="don't mirror the image")
    ap.add_argument("--worker", action="store_true", help="emit structured GUI events and accept stdin commands")
    args = ap.parse_args(argv)

    if args.worker:
        configure_stdio_utf8()

    cmd_queue = queue.Queue()
    if args.worker:
        start_stdin_listener(cmd_queue)

    stop_requested = False

    def _drain_commands():
        nonlocal stop_requested
        cmds = []
        while True:
            try:
                c = cmd_queue.get_nowait()
            except queue.Empty:
                break
            if c == "stop":
                stop_requested = True
            cmds.append(c)
        return cmds

    def _stop_check():
        _drain_commands()
        return stop_requested

    calib_path = os.path.join(get_app_dir(), CALIB_FILE)
    base = Baseline() if args.no_calibration else Baseline.load(calib_path)
    if base.generic and not args.calibrate and not args.no_calibration:
        print(
            f"No usable {CALIB_FILE}. Running on the generic baseline — everything is harder to\n"
            "trigger than it should be. Run:  python app.py --mode reaction --calibrate",
            flush=True,
        )

    emit(args.worker, "loading_models")
    model_paths = ensure_models(MODEL_URLS)
    if not args.skip_check:
        preflight(model_paths["face_landmarker.task"])

    emit(args.worker, "opening_camera", camera=args.camera)
    cap, frame = open_camera(args.camera, args.size)
    if cap is None or frame is None:
        msg = (
            f"Could not read from camera {args.camera}.\n"
            "  - try --camera 1\n"
            "  - check Windows Camera privacy settings or close other apps using the webcam"
        )
        emit(args.worker, "error", message=msg)
        sys.exit(msg)
    H, W = frame.shape[:2]
    print(f"Camera {args.camera}: {W}x{H}", flush=True)

    clock = Clock()
    window = WINDOW_TITLE

    if args.calibrate:
        emit(args.worker, "calibrating")
        face_det = vision.FaceLandmarker.create_from_options(
            vision.FaceLandmarkerOptions(
                base_options=mp_tasks.BaseOptions(model_asset_path=model_paths["face_landmarker.task"]),
                running_mode=vision.RunningMode.VIDEO,
                num_faces=1,
                output_face_blendshapes=True,
            )
        )
        try:
            new = run_calibration(cap, face_det, clock, args, W, H, window, stop_check=_stop_check)
        finally:
            face_det.close()
            cap.release()
            cv2.destroyAllWindows()
        if new is None:
            emit(args.worker, "stopped", reason="calibration_cancelled")
            sys.exit(0 if stop_requested else 1)
        new.save(calib_path)
        print(f"Saved {CALIB_FILE}. Now run:  python app.py --mode reaction", flush=True)
        emit(args.worker, "calibrated", made=new.made, samples=new.samples, path=calib_path)
        emit(args.worker, "stopped", reason="calibration_done")
        return

    print("Assets:", flush=True)
    emit(args.worker, "loading_assets")
    assets = {pose: load_asset(pose) for pose in POSES}

    emit(args.worker, "loading_detectors")
    face_det, hand_det, pose_det = build_detectors(model_paths)

    vcam = None
    if not args.no_vcam:
        try:
            import pyvirtualcam

            vcam = pyvirtualcam.Camera(width=W, height=H, fps=30, fmt=pyvirtualcam.PixelFormat.BGR)
            print(f"Virtual camera: '{vcam.device}'  <- pick this camera in Zoom / Meet", flush=True)
            emit(args.worker, "running_vcam", device=vcam.device, width=W, height=H)
        except Exception as e:
            print(f"Virtual camera unavailable ({e}). Preview-only.", flush=True)
            emit(args.worker, "running_preview", reason="vcam_unavailable", error=str(e), width=W, height=H)
    else:
        emit(args.worker, "running_preview", reason="preview_mode", width=W, height=H)

    motion = Motion()
    shown, hold, show_hud = None, 0, True
    arm = {p: 0 for p in POSES}
    shown_since = 0.0
    forced, forced_until = None, 0.0
    sm_center, sm_h = np.array([W / 2, H / 2], np.float32), H * 0.45
    print("Running. Focus the preview window: q quit, d HUD, c recalibrate, 1-9 0 - = [ ] test a pose", flush=True)

    try:
        while True:
            cmds = _drain_commands()
            if stop_requested:
                break
            do_recalibrate = False
            for c in cmds:
                if c == "hud":
                    show_hud = not show_hud
                elif c == "recalibrate":
                    do_recalibrate = True
                elif c.startswith("test:"):
                    pose_name = c.split(":", 1)[1]
                    if pose_name in POSES:
                        forced, forced_until = pose_name, time.monotonic() + 2.0

            if do_recalibrate:
                base = _recalibrate_live(cap, face_det, clock, args, W, H, window, _stop_check, calib_path, base)
                if stop_requested:
                    break
                motion, shown, hold = Motion(), None, 0
                arm = {p: 0 for p in POSES}

            ok, frame = cap.read()
            if not ok:
                print("Camera stopped returning frames.", flush=True)
                break
            if frame.shape[0] != H or frame.shape[1] != W:
                frame = cv2.resize(frame, (W, H))
            if not args.no_flip:
                frame = cv2.flip(frame, 1)

            ts = clock.next()
            mp_img = mp.Image(image_format=mp.ImageFormat.SRGB, data=cv2.cvtColor(frame, cv2.COLOR_BGR2RGB))
            fr = face_det.detect_for_video(mp_img, ts)
            hr = hand_det.detect_for_video(mp_img, ts)
            pr = pose_det.detect_for_video(mp_img, ts)
            face = (
                Face(fr.face_landmarks[0], fr.face_blendshapes[0] if fr.face_blendshapes else None, W, H)
                if fr.face_landmarks
                else None
            )
            hands = [Hand(h, W, H) for h in hr.hand_landmarks]
            body = Body(pr.pose_landmarks[0], W, H) if pr.pose_landmarks else None

            m = measure(face, base) if face is not None else {}
            tongue = tongue_score(frame, face, hands, over("tongue_jaw", m, "z_jaw", "jaw")) if face is not None else 0.0
            gesture = motion.update(hands, face)
            raw, dbg = decide(face, hands, body, tongue, gesture, m)

            fired = None
            for p in POSES:
                arm[p] = arm[p] + 1 if raw == p else 0
                if raw == p and arm[p] >= ARM.get(p, 3):
                    fired = p
            now = time.monotonic()
            if forced and now < forced_until:
                fired = forced
            if fired:
                if fired != shown:
                    shown_since = now
                shown, hold = fired, HOLD_FRAMES
            elif hold > 0:
                hold -= 1
            else:
                shown = None

            if face is not None:
                sm_center = 0.7 * sm_center + 0.3 * np.array(face.center, np.float32)
                sm_h = 0.7 * sm_h + 0.3 * face.h * FACE_SCALE

            if shown:
                asset = assets[shown]
                idx = asset.frame_at(int((now - shown_since) * 1000))
                h = int(min(sm_h, H * 0.98, (W * 0.98) / asset.aspect)) // 8 * 8
                sprite = asset.scaled(idx, max(h, 8))
                sh, sw = sprite.shape[:2]
                overlay(frame, sprite, int(sm_center[0] - sw / 2), int(sm_center[1] - sh / 2 - 0.05 * sh))

            if vcam:
                vcam.send(frame)
                vcam.sleep_until_next_frame()

            preview = frame
            if show_hud:
                preview = frame.copy()
                draw_hud(preview, shown, raw, dbg, face, hands, body, base)
            cv2.imshow(window, preview)
            key = cv2.waitKey(1) & 0xFF
            if key == ord("q") or window_closed(window):
                break
            if key == ord("d"):
                show_hud = not show_hud
            elif key == ord("c"):
                base = _recalibrate_live(cap, face_det, clock, args, W, H, window, _stop_check, calib_path, base)
                if stop_requested:
                    break
                motion, shown, hold = Motion(), None, 0
                arm = {p: 0 for p in POSES}
            elif 0 < key < 256 and chr(key) in TEST_KEYS:
                forced, forced_until = POSES[TEST_KEYS.index(chr(key))], now + 2.0
    finally:
        cap.release()
        face_det.close()
        hand_det.close()
        pose_det.close()
        if vcam:
            vcam.close()
        cv2.destroyAllWindows()
        emit(args.worker, "stopped", reason="exited")
