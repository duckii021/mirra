"""Fog-specific detector adapter and stable hand identities; no Reaction imports."""
from dataclasses import dataclass
import itertools

import numpy as np


@dataclass
class TrackedHand:
    id: int
    landmarks: np.ndarray
    handedness: str
    timestamp_s: float
    world: np.ndarray | None = None


@dataclass(frozen=True)
class MouthSample:
    openness: float
    center: tuple[float, float]
    timestamp_s: float
    pucker_score: float = 0.


class HandTracker:
    def __init__(self):
        self._hands = {}
        self._next = 0
        self._velocity = {}

    def update(self, detections: list, timestamp_s: float) -> list[TrackedHand]:
        self._hands = {key: h for key, h in self._hands.items() if timestamp_s - h.timestamp_s < .25}
        previous = list(self._hands.values())
        self._velocity = {key: value for key, value in self._velocity.items() if key in self._hands}
        result = []
        # At most two hands: evaluate every assignment rather than depend on detector order.
        assignments = itertools.product(range(-1, len(previous)), repeat=len(detections))
        best, best_score = None, float('inf')
        for assignment in assignments:
            selected = [v for v in assignment if v >= 0]
            if len(set(selected)) != len(selected): continue
            score = 0
            for (points, label), index in zip(detections, assignment):
                if index < 0:
                    score += .5
                    continue
                old = previous[index]
                distance = float(np.linalg.norm(points[0, :2] - old.landmarks[0, :2]))
                predicted = old.landmarks[0, :2] + self._velocity.get(old.id, np.zeros(2)) * min(.1, timestamp_s - old.timestamp_s)
                predicted_distance = float(np.linalg.norm(points[0, :2] - predicted))
                score += predicted_distance + (.25 if label and old.handedness and label != old.handedness else 0) if distance < .35 else 10
            if score < best_score:
                best, best_score = assignment, score
        for (points, label), index in zip(detections, best or []):
            if index < 0:
                self._next += 1
                identifier = self._next
            else:
                identifier = previous[index].id
                old = previous[index]
                dt = max(.001, timestamp_s - old.timestamp_s)
                velocity = (points[0, :2] - old.landmarks[0, :2]) / dt
                speed = float(np.linalg.norm(velocity))
                velocity *= min(1., 4 / max(speed, 1e-5))
                self._velocity[identifier] = .5 * self._velocity.get(identifier, np.zeros(2)) + .5 * velocity
            hand = TrackedHand(identifier, points, label, timestamp_s)
            self._hands[identifier] = hand
            result.append(hand)
        return result


class Detectors:
    def __init__(self, paths: dict):
        from mediapipe.tasks import python as tasks
        from mediapipe.tasks.python import vision
        self.hand = vision.HandLandmarker.create_from_options(vision.HandLandmarkerOptions(
            base_options=tasks.BaseOptions(model_asset_path=paths['hand_landmarker.task']),
            running_mode=vision.RunningMode.VIDEO, num_hands=2,
            min_hand_detection_confidence=.5, min_tracking_confidence=.5))
        self.tracker = HandTracker()
        self._timestamp = -1

    def detect(self, frame_rgb: np.ndarray, timestamp_s: float):
        import mediapipe as mp
        image = mp.Image(image_format=mp.ImageFormat.SRGB, data=np.ascontiguousarray(frame_rgb))
        timestamp = max(self._timestamp + 1, int(timestamp_s * 1000))
        self._timestamp = timestamp
        result = self.hand.detect_for_video(image, timestamp)
        observations = [(np.array([[p.x, p.y, p.z] for p in points], np.float32),
                         result.handedness[index][0].category_name)
                        for index, points in enumerate(result.hand_landmarks)]
        hands = self.tracker.update(observations, timestamp_s)
        # The tracker keeps detection order while assigning persistent IDs.
        for hand, joints in zip(hands, result.hand_world_landmarks):
            hand.world = np.array([(p.x, p.y, p.z) for p in joints], np.float32)
        return hands, None  # Preserve the inference tuple without face/mouth detection.

    def close(self) -> None:
        self.hand.close()
