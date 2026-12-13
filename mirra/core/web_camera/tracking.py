"""Run the three local MediaPipe tasks on a shared, bounded input stream."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
import json
from pathlib import Path
from threading import Event, Thread
from time import monotonic

import cv2

from mirra.core.paths import resolve_dir, resolve_mode_assets_dir


def landmarks(points):
    return [[round(p.x, 5), round(p.y, 5), round(p.z, 5),
             round(p.visibility if p.visibility is not None else 1, 3)] for p in points]


class Tracker:
    def __init__(self, *, track_face: bool = False):
        self.track_face = track_face
        self.frame = 0
        self.latest = None
        self.hands = {}
        self.body = ({}, b"")
        self.ready = Event()
        self.stop = Event()
        self.thread = Thread(target=self._run, daemon=True)
        self.thread.start()

    @property
    def result(self) -> tuple[bytes, bytes]:
        body, mask = self.body
        return json.dumps({"frame": self.frame, **body, **self.hands}, separators=(",", ":")).encode(), mask

    def submit(self, frame):
        self.frame += 1
        self.latest = frame
        self.ready.set()

    def close(self):
        self.stop.set()
        self.ready.set()
        self.thread.join(timeout=3)

    def _run(self):
        try:
            with ExitStack() as stack:
                self._track(stack)
        except Exception as exc:
            print(f"Camera tracking: {exc}", flush=True)
            self.hands = {"error": True}

    def _track(self, stack):
        import mediapipe as mp
        from mediapipe.tasks.python import BaseOptions, vision

        models = Path(resolve_dir("models"))

        def create(task, options, file, **kwargs):
            opts = options(base_options=BaseOptions(model_asset_path=str(file)),
                           running_mode=vision.RunningMode.VIDEO, **kwargs)
            return stack.enter_context(task.create_from_options(opts))

        hand = create(vision.HandLandmarker, vision.HandLandmarkerOptions,
                      models / "hand_landmarker.task", num_hands=2,
                      min_hand_detection_confidence=0.42, min_hand_presence_confidence=0.42)
        if self.track_face:
            face = create(vision.FaceLandmarker, vision.FaceLandmarkerOptions,
                          models / "face_landmarker.task", num_faces=1)
        else:
            local = Path(resolve_mode_assets_dir("christmas_tree")) / "mediapipe/models"
            segmenter = create(vision.ImageSegmenter, vision.ImageSegmenterOptions,
                               local / "selfie_segmenter_landscape.tflite",
                               output_confidence_masks=True, output_category_mask=False)
        pose = create(vision.PoseLandmarker, vision.PoseLandmarkerOptions,
                      models / "pose_landmarker_lite.task", num_poses=1)
        # Join before closing either model. Never enqueue work behind an old frame.
        pool = stack.enter_context(ThreadPoolExecutor(max_workers=1))
        pending = None
        next_profile = next_pose = next_hand = 0

        def track_body(rgb, now):
            nonlocal next_pose, next_profile
            previous, mask = self.body
            data = previous.copy()
            if self.track_face and now >= next_profile:
                image = mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb)
                faces = face.detect_for_video(image, now).face_landmarks
                data.update(face=landmarks(faces[0]) if faces else [], faceId=now)
                next_profile = now + (38 if faces else 80)
            elif now >= next_profile:
                tiny = cv2.resize(rgb, (256, 144))
                result = segmenter.segment_for_video(mp.Image(image_format=mp.ImageFormat.SRGB, data=tiny), now)
                confidence = result.confidence_masks[0].numpy_view()
                mask = cv2.convertScaleAbs(confidence, alpha=255).tobytes()
                data["mask"] = now
                next_profile = now + 78
            if now >= next_pose:
                image = mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb)
                poses = pose.detect_for_video(image, now).pose_landmarks
                data.update(pose=landmarks(poses[0]) if poses else [], poseId=now)
                next_pose = now + (115 if poses else 240)
            self.body = data, mask

        while not self.stop.is_set():
            self.ready.wait()
            self.ready.clear()
            frame = self.latest
            now = int(monotonic() * 1000)
            if frame is None or self.stop.is_set():
                continue
            if pending is not None and pending.done():
                pending.result()
                pending = None
            if pending is None and now >= min(next_pose, next_profile):
                small = cv2.resize(frame, (384, round(384 * frame.shape[0] / frame.shape[1])))
                pending = pool.submit(track_body, cv2.cvtColor(small, cv2.COLOR_BGR2RGB), now)
            if now < next_hand:
                continue
            height, width = frame.shape[:2]
            scale = min(1, 512 / max(width, height))
            small = cv2.resize(frame, (round(width * scale), round(height * scale)))
            rgb = cv2.cvtColor(small, cv2.COLOR_BGR2RGB)
            image = mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb)
            result = hand.detect_for_video(image, now)
            hands = result.hand_landmarks
            world = result.hand_world_landmarks
            self.hands = {"seq": now, "hands": [
                {"points": landmarks(points), "world": landmarks(coords),
                 "side": labels[0].category_name if labels else ""}
                for points, coords, labels in zip(hands, world, result.handedness)
            ]}
            next_hand = now + (26 if hands else 50)
