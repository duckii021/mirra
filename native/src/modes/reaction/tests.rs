use super::*;
fn config() -> crate::Config {
    crate::parse(["--mode", "reaction"].map(String::from).into_iter()).unwrap()
}
fn face() -> Detection {
    let mut p = vec![[0.5, 0.5, 0.]; 478];
    p[10] = [0.5, 0.3, 0.];
    p[152] = [0.5, 0.7, 0.];
    p[234][0] = 0.4;
    p[454][0] = 0.6;
    p[13][1] = 0.6;
    p[14][1] = 0.6;
    p[33][1] = 0.43;
    p[263][1] = 0.43;
    Detection {
        landmarks: vec![p],
        ..Default::default()
    }
}
#[test]
fn channels_and_calibration_use_the_same_units() {
    let s = Scene::new((1280, 720), false);
    let mut d = face();
    let f = Face::read(&s, &d).unwrap();
    let b = Baseline::default();
    let classify = |d: &Detection, b: &Baseline| {
        decide(
            Some(&f),
            &[],
            &Detection::default(),
            d,
            b,
            0.,
            Context {
                face_w: f.w,
                ..Default::default()
            },
        )
    };
    assert_eq!(classify(&d, &b), None);
    d.scores.insert("jawOpen".into(), 0.55);
    assert_eq!(classify(&d, &b), Some(9));
    let trained = Baseline(json!({"mean":{"jawOpen":0.5},"sigma":{"jawOpen":0.03}}));
    assert_eq!(classify(&d, &trained), None);
    d.tongue = 0.8;
    assert_eq!(classify(&d, &b), Some(8));
    d.scores.clear();
    for key in ["noseSneerLeft", "noseSneerRight"] {
        d.scores.insert(key.into(), 0.5);
    }
    assert_eq!(classify(&d, &b), Some(10));
    d.scores.clear();
    d.landmarks[0][1][0] = 0.56;
    for key in ["eyeBlinkLeft", "eyeBlinkRight"] {
        d.scores.insert(key.into(), 0.7);
    }
    let turned = Face::read(&s, &d).unwrap();
    assert_eq!(
        decide(
            Some(&turned),
            &[],
            &Detection::default(),
            &d,
            &b,
            0.,
            Context {
                face_w: turned.w,
                ..Default::default()
            },
        ),
        Some(12)
    );
    let mirror = Face::read(&Scene::new((1280, 720), true), &d).unwrap();
    assert!((turned.turn + mirror.turn).abs() < 0.001);
}
#[test]
fn elbows_and_loss_of_tracking() {
    let s = Scene::new((1280, 720), true);
    let mut d = face();
    let f = Face::read(&s, &d).unwrap();
    let base = Baseline::default();
    let mut pose = Detection::default();
    let ctx = Context {
        face_w: f.w,
        ..Default::default()
    };
    assert_eq!(decide(None, &[], &pose, &d, &base, 0., ctx), Some(13));
    pose.visible = true;
    let mut p = vec![[0.5, 0.7, 0.]; 33];
    p[13][1] = 0.2;
    p[14][1] = 0.2;
    pose.landmarks.push(p);
    assert_eq!(decide(None, &[], &pose, &d, &base, 0., ctx), None);
    assert_eq!(decide(Some(&f), &[], &pose, &d, &base, 0., ctx), Some(4));
    d.scores.insert("jawOpen".into(), 0.4);
    assert_eq!(decide(Some(&f), &[], &pose, &d, &base, 0., ctx), Some(3));
}
#[test]
fn all_shortcuts_and_animation_assets() {
    let mut c = config();
    c.root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned();
    let mut r = Reaction::new(&c);
    let now = Instant::now();
    r.arm(Some(13), now);
    assert_eq!(r.shown, None);
    r.arm(Some(13), now + Duration::from_millis(500));
    assert_eq!(r.shown, Some(13));
    r.reset_tracking();
    for (i, name) in POSES.iter().enumerate() {
        r.command(&format!("test:{name}"));
        r.arm(None, Instant::now());
        assert_eq!(r.shown, Some(i));
        for _ in 0..if [5, 11, 13].contains(&i) { 2 } else { 1 } {
            let deadline = Instant::now() + Duration::from_secs(3);
            loop {
                r.player.render(&mut r.scene, r.center, r.height);
                if r.scene.picture.is_some() {
                    break;
                }
                assert!(Instant::now() < deadline, "missing {name}");
                std::thread::sleep(Duration::from_millis(8));
            }
        }
    }
}

#[test]
fn hand_pose_priority_matches_reaction_catalog() {
    let s = Scene::new((1000, 1000), false);
    let d = face();
    let f = Face::read(&s, &d).unwrap();
    let classify = |samples: &[Vec<[f32; 3]>], speed| {
        let hands = samples
            .iter()
            .filter_map(|p| Hand::read(&s, p))
            .collect::<Vec<_>>();
        decide(
            Some(&f),
            &hands,
            &Detection::default(),
            &d,
            &Baseline::default(),
            speed,
            Context {
                face_w: f.w,
                ..Default::default()
            },
        )
    };
    let palm = |x, y| vec![[x, y, 0.]; 21];
    let mut top = palm(0.4, 0.3);
    top[9][0] = 0.5;
    let mut under = palm(0.4, 0.5);
    under[9][1] = 0.4;
    under[12] = [0.43, 0.29, 0.];
    assert_eq!(classify(&[under, top], 0.), Some(0));
    let mut a = palm(0.3, 0.6);
    let mut b = palm(0.7, 0.6);
    for p in [&mut a, &mut b] {
        p[4] = [0.5, 0.8, 0.];
        p[8] = [0.5, 0.72, 0.];
    }
    assert_eq!(classify(&[a, b], 0.), Some(1));
    assert_eq!(classify(&[palm(0.47, 0.6), palm(0.54, 0.6)], 0.), Some(2));
    assert_eq!(classify(&[palm(0.5, 0.5)], 0.), Some(5));
    let mut finger = palm(0.3, 0.6);
    finger[8] = [0.5, 0.6, 0.];
    assert_eq!(classify(&[finger], 0.), Some(6));
    let mut open = palm(0.2, 0.4);
    for i in [8, 12, 16, 20] {
        open[i][1] = 0.22;
    }
    assert_eq!(classify(&[open], 0.), Some(7));
    assert_eq!(classify(&[palm(0.35, 0.8)], 0.06), Some(11));
}

#[test]
fn talking_to_wall_gif_loops_past_first_cycle_with_visible_frames() {
    let mut c = config();
    c.root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_owned();
    let mut r = Reaction::new(&c);
    r.player.switch(Some(11));
    let mut decoded = 0usize;
    let deadline = Instant::now() + Duration::from_secs(15);
    while decoded < 110 {
        assert!(Instant::now() < deadline, "only decoded {decoded} frames");
        r.scene.sprites.clear();
        r.player.render(&mut r.scene, r.center, r.height);
        if let Some(pic) = r.scene.picture.as_ref() {
            assert!(pic.width() > 0 && pic.height() > 0);
            assert!(
                pic.pixels().any(|p| p[3] > 0),
                "blank transparent frame at {decoded}"
            );
            decoded += 1;
        }
        if decoded > 0 {
            assert!(
                r.scene
                    .sprites
                    .iter()
                    .any(|v| v[6] == -7. && v[2] > 0. && v[3] > 0.),
                "missing sprite after {decoded} decoded frames"
            );
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

#[test]
fn talking_to_wall_requires_sustained_waving_and_scales_skipped_frames() {
    let mut r = Reaction::new(&config());
    let now = Instant::now();
    r.arm(Some(11), now);
    r.arm(Some(11), now + Duration::from_millis(240));
    assert_eq!(r.shown, None);
    r.arm(Some(11), now + Duration::from_millis(400));
    assert_eq!(r.shown, Some(11));

    // Across 3 skipped capture frames, moving 1.5x face-width stays below fw * elapsed.
    let energy = motion_energy(
        0.,
        &[Point::new(100., 200.)],
        &[Point::new(400., 200.)],
        200.,
        3.,
    );
    assert!(energy > 0.2);
}

#[test]
fn time_out_accepts_jesus_cross_and_survives_face_or_back_hand_occlusion() {
    let s = Scene::new((1000, 1000), false);
    let d = face();
    let f = Face::read(&s, &d).unwrap();
    let hand_pts = |wrist: [f32; 3], knuckle: [f32; 3], middle: [f32; 3]| {
        let mut p = vec![wrist; 21];
        p[9] = knuckle;
        p[12] = middle;
        p
    };
    // Cross ("+"): vertical hand extends well above the horizontal hand, intersecting near its center.
    let horiz = hand_pts([0.36, 0.48, 0.], [0.54, 0.48, 0.], [0.64, 0.48, 0.]);
    let vert = hand_pts([0.50, 0.64, 0.], [0.50, 0.46, 0.], [0.50, 0.25, 0.]);
    let hands = vec![
        Hand::read(&s, &vert).unwrap(),
        Hand::read(&s, &horiz).unwrap(),
    ];
    let base = Baseline::default();
    let pose = Detection::default();

    let initial = Context {
        face_w: f.w,
        ..Default::default()
    };
    assert_eq!(
        decide(Some(&f), &hands, &pose, &d, &base, 0., initial),
        Some(0)
    );
    // Face occluded when holding the cross in front of the face:
    assert_eq!(decide(None, &hands, &pose, &d, &base, 0., initial), Some(0));

    // Occluded back hand while holding stationary after time_out is active:
    let active = Context {
        face_w: f.w,
        shown: Some(0),
        timeout_palms: Some([hands[0].palm, hands[1].palm]),
    };
    assert_eq!(
        decide(None, &hands[..1], &pose, &d, &base, 0., active),
        Some(0)
    );

    // Lowering / moving the remaining hand far away releases time_out:
    let moved = Hand::read(
        &s,
        &hand_pts([0.85, 0.96, 0.], [0.85, 0.90, 0.], [0.85, 0.86, 0.]),
    )
    .unwrap();
    assert_eq!(
        decide(Some(&f), &[moved], &pose, &d, &base, 0., active),
        None
    );
}

#[test]
fn talking_to_wall_stays_active_when_hands_stop_moving_until_lowered() {
    let s = Scene::new((1000, 1000), false);
    let d = face();
    let f = Face::read(&s, &d).unwrap();
    let base = Baseline::default();
    let pose = Detection::default();
    let hand_at = |x: f32, y: f32| {
        let mut p = vec![[x, y, 0.]; 21];
        p[9] = [x, y - 0.08, 0.];
        Hand::read(&s, &p).unwrap()
    };
    let mid_hands = vec![hand_at(0.35, 0.65), hand_at(0.65, 0.65)];

    // Idle hands do not trigger talking_to_wall until motion exceeds threshold.
    let idle_ctx = Context {
        face_w: f.w,
        ..Default::default()
    };
    assert_eq!(
        decide(Some(&f), &mid_hands, &pose, &d, &base, 0., idle_ctx),
        None
    );
    assert_eq!(
        decide(Some(&f), &mid_hands, &pose, &d, &base, 0.06, idle_ctx),
        Some(11)
    );

    // Once active, stopping hand motion keeps talking_to_wall alive (even if face is blocked).
    let active_ctx = Context {
        face_w: f.w,
        shown: Some(11),
        timeout_palms: None,
    };
    assert_eq!(
        decide(Some(&f), &mid_hands, &pose, &d, &base, 0., active_ctx),
        Some(11)
    );
    assert_eq!(
        decide(None, &mid_hands, &pose, &d, &base, 0., active_ctx),
        Some(11)
    );

    // Lowering hands out of view stops talking_to_wall.
    let lowered = vec![hand_at(0.35, 0.97)];
    assert_eq!(
        decide(Some(&f), &lowered, &pose, &d, &base, 0., active_ctx),
        None
    );

    // Transitioning from talking_to_wall directly into time_out works seamlessly.
    let mut horiz = vec![[0.36, 0.48, 0.]; 21];
    horiz[9] = [0.54, 0.48, 0.];
    horiz[12] = [0.64, 0.48, 0.];
    let mut vert = vec![[0.50, 0.64, 0.]; 21];
    vert[9] = [0.50, 0.46, 0.];
    vert[12] = [0.50, 0.25, 0.];
    let cross = vec![
        Hand::read(&s, &horiz).unwrap(),
        Hand::read(&s, &vert).unwrap(),
    ];
    assert_eq!(
        decide(Some(&f), &cross, &pose, &d, &base, 0., active_ctx),
        Some(0)
    );

    // A 1-frame flicker in arm() refreshes hold immediately when shown == Some(11).
    let mut r = Reaction::new(&config());
    let t0 = Instant::now();
    r.arm(Some(11), t0);
    r.arm(Some(11), t0 + Duration::from_millis(400));
    assert_eq!(r.shown, Some(11));
    r.arm(None, t0 + Duration::from_millis(433));
    assert_eq!(r.shown, Some(11));
    r.arm(Some(11), t0 + Duration::from_millis(700));
    assert_eq!(r.shown, Some(11));
    assert!(r.hold > t0 + Duration::from_millis(1300));
}
