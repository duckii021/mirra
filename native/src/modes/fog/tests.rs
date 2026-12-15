use super::*;
use crate::tracking::Detection;
fn fixture() -> Fog {
    let c = crate::parse(
        ["--mode", "fog_mirror", "--size", "320x240"]
            .map(String::from)
            .into_iter(),
    )
    .unwrap();
    assert_eq!(c.tracking, vec![Kind::Hands]);
    Fog::new(&c)
}
fn hand(x: f32, palm: bool) -> Vec<[f32; 3]> {
    let mut p = vec![[x, 0.65, 0.]; 21];
    p[0][1] = 0.8;
    p[4][0] += 0.16;
    for i in [8, 12, 16, 20] {
        p[i][1] = if palm || i == 8 { 0.44 } else { 0.7 };
    }
    p
}
#[test]
fn palm_pair_guard_and_mirror() {
    let mut f = fixture();
    let mut d = Detection {
        landmarks: vec![hand(0.22, true)],
        ..Default::default()
    };
    let scene = Scene::new((320, 240), true);
    let mut step = |d: &Detection, t| f.tracker.update(d, &scene, t, &f.settings);
    assert_eq!(step(&d, 0.)[0].action, Action::Idle);
    step(&d, 0.18);
    let one = step(&d, 0.32);
    assert_eq!(one[0].action, Action::Fog);
    assert!(one[0].p.x > 0.7);
    d.landmarks.push(hand(0.78, true));
    assert_eq!(step(&d, 0.4)[0].action, Action::Idle);
    d.landmarks.reverse();
    let both = step(&d, 0.52);
    assert!(both.iter().all(|s| s.action == Action::Wipe));
    assert!(both[0].p.x > both[1].p.x);
    d.landmarks.pop();
    assert_eq!(step(&d, 0.6)[1].action, Action::Idle);
    assert_eq!(step(&d, 0.79)[1].action, Action::Idle);
    assert_eq!(step(&d, 0.95)[1].action, Action::Fog);
}
#[test]
fn pointing_delay_gap_and_undo() {
    let mut f = fixture();
    let mut d = Detection {
        landmarks: vec![hand(0.3, false)],
        ..Default::default()
    };
    let scene = Scene::new((320, 240), true);
    let mut step = |d: &Detection, t| f.tracker.update(d, &scene, t, &f.settings);
    assert_eq!(step(&d, 0.)[0].action, Action::Idle);
    assert_eq!(step(&d, 0.09)[0].action, Action::Idle);
    let sample = step(&d, 0.11);
    assert_eq!(sample[0].action, Action::Draw);
    let l = f.scene.fog.as_mut().unwrap();
    f.mask.upload(l);
    assert!(!l.visible);
    f.mask.reset(0.55);
    f.mask.apply(&sample, 0.06, &f.settings);
    f.mask.upload(l);
    assert!(l.pixels.contains(&0));
    assert!(f.mask.can_undo());
    let gap = step(&Detection::default(), 0.16);
    assert_eq!(gap[0].action, Action::Gap);
    f.mask.apply(&gap, 0.05, &f.settings);
    d.landmarks[0][8][0] += 0.025;
    let next = step(&d, 0.19);
    assert!(next[0].continuous);
    f.mask.apply(&next, 0.03, &f.settings);
    f.mask.undo();
    f.mask.apply(&next, 0.04, &f.settings);
    f.mask.upload(l);
    assert!(!f.mask.can_undo() && l.pixels.iter().all(|p| *p > 0));
}
#[test]
fn wiped_area_survives_undo() {
    let mut f = fixture();
    f.mask.reset(0.55);
    let sample = |a, x, cont| {
        [
            Sample {
                action: a,
                p: Point::new(x, 0.5),
                span: 0.1,
                continuous: cont,
                progress: 0.,
            },
            Sample::default(),
        ]
    };
    for s in [
        sample(Action::Draw, 0.1, false),
        sample(Action::Wipe, 0.5, false),
        sample(Action::Wipe, 0.66, true),
    ] {
        f.mask.apply(&s, 0.08, &f.settings);
    }
    f.mask.undo();
    let l = f.scene.fog.as_mut().unwrap();
    f.mask.upload(l);
    assert_eq!(l.pixels[120 * 320 + 32], 140);
    assert!(l.pixels[120 * 320 + 180] < 140);
}
#[test]
fn revisions_are_atomic_and_session_scoped() {
    let mut f = fixture();
    let cfg = |session: &str, rev: u32, patch: Value| json!({"type":"configure","session":session,"revision":rev,"patch":patch});
    let id = f.session.clone();
    f.process(&cfg(&id, 3, json!({"blur":30}))).unwrap();
    f.process(&cfg("stale", 4, json!({"blur":5}))).unwrap();
    f.process(&cfg(&id, 2, json!({"blur":8}))).unwrap();
    assert!(f
        .process(&cfg(&id, 4, json!({"blur":25,"wipe_strength":-1})))
        .is_err());
    assert_eq!(f.settings.num("blur"), 30.);
    assert_eq!(f.revision, Some(3));
    assert!(f.process(&json!({"session":id,"type":"command","request_id":"id","name":"save_png","payload":{"path":"relative.png"}})).is_err());
}

#[test]
fn end_on_pointer_uses_world_bones_not_just_flat_landmarks() {
    let mut f = fixture();
    let mut world = vec![[0.; 3]; 21];
    for (i, j) in world[5..9].iter_mut().enumerate() {
        j[2] = -(i as f32) * 0.02;
    }
    let mut hand = hand(0.25, false);
    hand[8][1] = hand[6][1];
    let d = Detection {
        landmarks: vec![hand],
        world: vec![world],
        ..Default::default()
    };
    f.tracker.update(&d, &f.scene, 0., &f.settings);
    let samples = f.tracker.update(&d, &f.scene, 0.11, &f.settings);
    assert_eq!(samples[0].action, Action::Draw);
}

#[test]
fn mouse_draws_with_undo_and_wipes_independently_of_gesture_switches() {
    let mut f = fixture();
    f.settings
        .apply(&json!({"draw_enabled": false, "wipe_enabled": false}))
        .unwrap();

    // Clear glass: clicking and dragging does not create fog or pollute undo history.
    f.cursor_moved((160., 120.), (320, 240));
    f.mouse_button(MouseButton::Left, true);
    f.cursor_moved((200., 120.), (320, 240));
    f.mouse_button(MouseButton::Left, false);
    assert!(!f.mask.has_fog() && !f.mask.can_undo());

    f.mask.reset(0.55);
    let win = (320, 340); // 320x240 viewport with 50px top/bottom letterbox bars.
    f.cursor_moved((160., 20.), win);
    f.mouse_button(MouseButton::Left, true);
    f.mouse_button(MouseButton::Left, false);
    assert!(!f.mask.can_undo());

    f.cursor_moved((80., 170.), win);
    f.mouse_button(MouseButton::Left, true);
    f.cursor_moved((160., 170.), win);
    f.cursors();
    assert!(f.scene.sprites.is_empty());

    {
        let l = f.scene.fog.as_mut().unwrap();
        f.mask.upload(l);
        assert_eq!(l.pixels[120 * 320 + 80], 0);
        assert_eq!(l.pixels[120 * 320 + 160], 0);
        assert!(f.mask.can_undo());
    }

    // Undo mid-stroke pauses the active stroke until mouse release.
    f.mask.undo();
    f.cursor_moved((240., 170.), win);
    f.mouse_button(MouseButton::Left, false);
    {
        let l = f.scene.fog.as_mut().unwrap();
        f.mask.upload(l);
        assert_eq!(l.pixels[120 * 320 + 80], 140);
        assert_eq!(l.pixels[120 * 320 + 240], 140);
    }

    // Draw stroke, then right-drag wipe; Undo reverts only the draw stroke.
    f.cursor_moved((80., 170.), win);
    f.mouse_button(MouseButton::Left, true);
    f.cursor_moved((160., 170.), win);
    f.mouse_button(MouseButton::Left, false);

    f.cursor_moved((160., 230.), win);
    f.mouse_button(MouseButton::Right, true);
    f.cursor_moved((240., 230.), win);
    f.mouse_button(MouseButton::Right, false);

    f.mask.undo();
    let l = f.scene.fog.as_mut().unwrap();
    f.mask.upload(l);
    assert_eq!(l.pixels[120 * 320 + 80], 140);
    assert_eq!(l.pixels[120 * 320 + 160], 140);
    assert!(l.pixels[180 * 320 + 200] < 140);
}

#[test]
fn active_mouse_stroke_suppresses_incidental_hand_auto_fog() {
    let mut f = fixture();
    f.mask.reset(0.55);
    f.cursor_moved((80., 120.), (320, 240));
    f.mouse_button(MouseButton::Left, true);

    let d = Detection {
        landmarks: vec![hand(0.22, true)],
        ..Default::default()
    };
    f.step_hands(&d, 0.0);
    f.step_hands(&d, 0.2);
    f.step_hands(&d, 0.35);
    assert_eq!(f.samples[0].action, Action::Idle);

    let l = f.scene.fog.as_mut().unwrap();
    f.mask.upload(l);
    assert_eq!(l.pixels[0], 140);
}
