"""Reaction thresholds, calibration settings and model URLs."""

MODE_ID = "reaction"
WINDOW_TITLE = "Mirra - Reaction (q quit, d HUD, c recalibrate, 1-9 0 - = [ ] test)"

POSES = [
    "time_out",
    "heart",
    "cover_nose",
    "crashing_out",
    "dance",
    "nose_closed",
    "flirty",
    "hand_up",
    "tongue_out",
    "open_mouth",
    "disgusted",
    "talking_to_wall",
    "suspicious",
    "spin",
]

TEST_KEYS = "1234567890-=[]"

FACE_SCALE = 2.0

HOLD_FRAMES = 10

ARM = {
    "spin": 15,
    "suspicious": 8,
    "talking_to_wall": 6,
    "dance": 6,
    "crashing_out": 4,
    "open_mouth": 4,
    "tongue_out": 5,
    "disgusted": 5,
}

Z = dict(
    jaw_open=6.0,
    scream_jaw=3.5,
    tongue_jaw=3.5,
    sneer=4.5,
    disgust=14.0,
    squint=4.0,
)

Z_CAP = 8.0

FLOOR = dict(
    jaw_open=0.30,
    scream_jaw=0.18,
    tongue_jaw=0.18,
    sneer=0.06,
    squint=0.18,
)

T = dict(
    tongue=0.5,
    head_turn=0.15,
    gesture=0.035,
)

CALIB_FILE = "calibration_reaction.json"

CALIB_SECONDS = 7.0

CALIB_WARMUP = 1.5

CALIB_MIN_SAMPLES = 30

SIGMA_FLOOR = 0.015

SIGMA_CEIL = 0.080

CALIB_VERSION = 1

GENERIC_SIGMA = 0.035

GENERIC_MEAN = {
    "jawOpen": 0.08,
    "eyeSquintLeft": 0.10,
    "eyeSquintRight": 0.10,
    "eyeBlinkLeft": 0.10,
    "eyeBlinkRight": 0.10,
    "noseSneerLeft": 0.03,
    "noseSneerRight": 0.03,
    "browDownLeft": 0.06,
    "browDownRight": 0.06,
    "mouthFrownLeft": 0.05,
    "mouthFrownRight": 0.05,
    "mouthUpperUpLeft": 0.05,
    "mouthUpperUpRight": 0.05,
}

INNER_LIPS = [78, 95, 88, 178, 87, 14, 317, 402, 318, 324, 308, 415, 310, 311, 312, 13, 82, 81, 80, 191]

MODEL_URLS = {
    "face_landmarker.task": "https://storage.googleapis.com/mediapipe-models/face_landmarker/face_landmarker/float16/1/face_landmarker.task",
    "hand_landmarker.task": "https://storage.googleapis.com/mediapipe-models/hand_landmarker/hand_landmarker/float16/1/hand_landmarker.task",
    "pose_landmarker_lite.task": "https://storage.googleapis.com/mediapipe-models/pose_landmarker/pose_landmarker_lite/float16/1/pose_landmarker_lite.task",
}
