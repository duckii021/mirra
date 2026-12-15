use super::*;

fn demo(flip: bool) -> Snowman {
    let mut snow = Snowman::new((1280, 720), flip);
    let mut points = vec![[0.4, 0.36, 0.]; 478];
    let indices = [
        10, 338, 297, 332, 284, 251, 389, 356, 454, 323, 361, 288, 397, 365, 379, 378, 400, 377,
        152, 148, 176, 149, 150, 136, 172, 58, 132, 93, 234, 127, 162, 21, 54, 103, 67, 109,
    ];
    for (i, k) in indices.iter().enumerate() {
        let a = i as f32 * TAU / 36.;
        points[*k] = [0.4 + 0.039 * a.sin(), 0.36 - 0.08 * a.cos(), 0.];
    }
    snow.face = Face::read(&snow.scene, &points);
    snow.advance(0.033);
    snow
}

fn drop_at(snow: &mut Snowman, gear: Gear, p: Point) {
    snow.held = Some(Drag {
        owner: Owner::Keyboard,
        view: View {
            gear,
            p,
            r: 30.,
            angle: 0.,
        },
        lane: Some(0),
        original: None,
    });
    snow.finish(true);
}

#[test]
fn mask_tracks_mirrored_face_and_diagnostics_are_private() {
    for flip in [false, true] {
        let mut s = demo(flip);
        s.paint();
        let (p, _) = s.scene.mask_window.unwrap();
        assert!((p.x - if flip { 768. } else { 512. }).abs() < 1.);
        assert_eq!(s.scene.mask[MASK_W * (MASK_H / 2) + MASK_W / 2], 255);
        assert_eq!(s.scene.mask[0], 0);
        let split = s.scene.split as usize;
        assert!(s.scene.sprites[..split].iter().any(|v| v[6] == 161.));
        assert!(s.scene.sprites[..split]
            .iter()
            .all(|v| v[6] != DEBUG as f32));
        assert_eq!(s.scene.sprites[split][6], DEBUG as f32);
        s.missing = 0.5;
        s.advance(0.033);
        s.paint();
        assert!(s.body.is_none() && s.scene.sprites.iter().all(|v| v[6] < 160.));
    }
}

#[test]
fn branch_glove_relationship_and_unique_slots() {
    let mut s = demo(true);
    let body = s.body.unwrap();
    let chest = body.balls[1].p;
    drop_at(&mut s, Gear::Glove(0), chest);
    assert!(s.items.is_empty());
    drop_at(&mut s, Gear::Branch(0), body.balls[1].at(0.85, 0.));
    drop_at(&mut s, Gear::Glove(3), chest);
    drop_at(&mut s, Gear::Glove(6), chest);
    assert_eq!(s.items.len(), 2);
    assert!(s.items[1].view(&body, &s.items).is_some());
    drop_at(&mut s, Gear::Scarf(0), chest);
    drop_at(&mut s, Gear::Scarf(1), chest);
    assert_eq!(s.items.len(), 3);
    let p = s.items[0].view(&body, &s.items).unwrap().p;
    s.begin(Owner::Mouse, p);
    s.motion(Owner::Mouse, Point::default());
    s.finish(true);
    assert_eq!(s.items.len(), 1);
    assert_eq!(s.items[0].gear, Gear::Scarf(1));
}

#[test]
fn both_lanes_drag_and_melt_resets() {
    let mut s = demo(false);
    let p = s
        .belt
        .iter()
        .find(|(_, v)| v.gear == Gear::Scarf(0))
        .unwrap()
        .1
        .p;
    assert!(s.belt.iter().any(|(_, v)| v.p.x > 1100.));
    s.begin(Owner::Mouse, p);
    s.motion(Owner::Mouse, s.body.unwrap().balls[1].p);
    s.finish(true);
    assert_eq!(s.items.len(), 1);
    s.begin(Owner::Hand(1), s.sun().0);
    s.advance(0.033);
    assert!(s.melt.is_some() && s.belt.is_empty() && s.falling.len() == 1);
    for _ in 0..250 {
        s.advance(0.033)
    }
    assert!(s.melt.is_none() && s.items.is_empty() && s.falling.is_empty() && !s.belt.is_empty());
}

#[test]
fn scarf_only_catches_the_visible_band_and_tail() {
    let mut s = demo(false);
    let chest = s.body.unwrap().balls[1].p;
    drop_at(&mut s, Gear::Scarf(0), chest);
    let v = s.items[0].view(&s.body.unwrap(), &s.items).unwrap();
    assert!(v.p.y - v.r * 0.15 > s.body.unwrap().face.chin_y());
    s.begin(Owner::Hand(0), shift(v.p, v.angle, -v.r * 0.52, v.r * 0.66));
    assert!(s.held.is_none());
    s.begin(Owner::Hand(0), shift(v.p, v.angle, v.r * 0.54, v.r * 0.66));
    assert!(s.held.is_some());
}

#[test]
fn mode_needs_face_instead_of_segmentation() {
    let c = crate::parse("--mode snowman".split_whitespace().map(String::from)).unwrap();
    assert_eq!(c.tracking, vec![Kind::Hands, Kind::Pose, Kind::Face]);
}

#[test]
fn pinch_in_progress_cannot_steal_manual_drop() {
    let mut snow = demo(false);
    let center = snow.body.unwrap().balls[1].p;
    let mut world = vec![[0.; 3]; 21];
    world[9] = [0., 1., 0.];
    for i in [4, 8, 12, 16, 20] {
        world[i] = [0., 1., -1.]
    }
    let mut gesture = crate::tracking::Detection {
        landmarks: vec![vec![[center.x / 1280., center.y / 720., 0.]; 21]],
        world: vec![world],
        ..Default::default()
    };
    let start = snow
        .belt
        .iter()
        .find(|(_, v)| v.gear == Gear::Coal)
        .unwrap()
        .1
        .p;
    snow.begin(Owner::Mouse, start);
    snow.track(&gesture);
    snow.motion(Owner::Mouse, center);
    snow.finish(true);
    snow.track(&gesture);
    assert_eq!(snow.items.len(), 1);
    assert!(snow.held.is_none());
    gesture.world[0][4] = [4., 0., 0.];
    snow.track(&gesture);
    gesture.world[0][4] = [0., 1., -1.];
    snow.track(&gesture);
    assert!(snow.held.is_some());
    snow.manual(Owner::Mouse, snow.sun().0);
    assert!(snow.melt.is_some());
}

#[test]
fn wrapped_foil_is_clipped_on_both_sides_of_the_face_and_sparkles() {
    let mut snow = demo(true);
    snow.belt.clear();
    let body = snow.body.unwrap();
    drop_at(&mut snow, Gear::Tinsel(4), body.face.p);
    assert_eq!(snow.items[0].ball, 2);
    let face = body.face;
    assert!(snow.items[0]
        .wrap(&body)
        .filter(|(_, depth)| *depth > 0.)
        .all(|(p, _)| p.dist(face.p) > face.height * 0.56));
    drop_at(
        &mut snow,
        Gear::Tinsel(2),
        Point::new(face.p.x, face.p.y + face.height * 0.3),
    );
    assert!(snow.items[1].local.y > 0.);
    assert!(snow.items[1]
        .wrap(&body)
        .filter(|(_, depth)| *depth > 0.)
        .all(|(p, _)| p.dist(face.p) > face.height * 0.56));
    snow.paint();
    let head = snow
        .scene
        .sprites
        .iter()
        .position(|v| v[6] == 161.)
        .unwrap();
    let strands = |s: &Snowman| {
        s.scene
            .sprites
            .iter()
            .enumerate()
            .filter(|(_, v)| v[6] == RECT as f32)
            .map(|(i, v)| (i, *v))
            .collect::<Vec<_>>()
    };
    let first = strands(&snow);
    assert!(first.iter().any(|(i, _)| *i < head));
    assert!(first.iter().any(|(i, _)| *i > head));
    for (_, v) in &first {
        assert_eq!(v[7], 1.);
        assert_eq!(v[14..18], snow.scene.sprites[head][14..18]);
    }
    snow.time += 0.8;
    snow.paint();
    let next = strands(&snow);
    assert!(first.iter().take(50).any(|(_, a)| next
        .iter()
        .any(|(_, b)| a[..2] == b[..2] && a[8..11] != b[8..11])));
}

#[test]
fn chest_foil_is_behind_head_and_can_be_picked_along_the_curve() {
    let mut snow = demo(false);
    snow.belt.clear();
    let body = snow.body.unwrap();
    drop_at(&mut snow, Gear::Tinsel(1), body.balls[1].at(0., -0.53));
    assert_eq!(snow.items[0].ball, 1);
    snow.paint();
    let head = snow
        .scene
        .sprites
        .iter()
        .position(|v| v[6] == 161.)
        .unwrap();
    assert!(snow.scene.sprites[..head]
        .iter()
        .any(|v| v[6] == RECT as f32));
    assert!(snow.scene.sprites[head..]
        .iter()
        .all(|v| v[6] != RECT as f32));
    let (q, _) = snow.items[0].wrap(&body).find(|(_, z)| *z > 0.1).unwrap();
    snow.begin(Owner::Mouse, q);
    assert!(snow.held.is_some());
}

#[test]
fn scarf_straddles_the_chest_with_one_shared_pivot() {
    let mut s = demo(false);
    s.belt.clear();
    let body = s.body.unwrap();
    drop_at(&mut s, Gear::Scarf(8), body.balls[1].p);
    s.paint();
    let sprites = &s.scene.sprites;
    let find = |tile| sprites.iter().position(|v| v[6] == tile).unwrap();
    let (rear, head, front) = (find(33.), find(161.), find(170.));
    assert!(rear < head && head < front);
    assert!(sprites[rear..head].iter().any(|v| v[6] == 160.));
    assert_eq!(sprites[rear][..6], sprites[front][..6]);
    assert_eq!(sprites[rear][7], 1.);
    assert_eq!(sprites[front][7], 1.);
}

#[test]
fn headgear_uses_close_up_art_on_the_snowman() {
    for gear in [Gear::Hat, Gear::Cap, Gear::Santa, Gear::Ears, Gear::Antlers] {
        assert!(gear.tile(false) < 64);
        assert!((171..=175).contains(&gear.tile(true)));
    }
}

#[test]
fn baked_scarves_have_separate_back_and_front_panels() {
    let atlas = image::load_from_memory(Mode::Snowman.atlas())
        .unwrap()
        .into_rgba8();
    assert_eq!(atlas.dimensions(), (2048, 4096));
    for i in 0..9 {
        let rear = 25 + i;
        let front = 2 + i;
        let behind = |y: u32| atlas.get_pixel(rear % 8 * 256 + 128, rear / 8 * 256 + y / 2)[3];
        let ahead = |y| atlas.get_pixel(front % 4 * 512 + 256, 2048 + front / 4 * 512 + y)[3];
        assert!(behind(54) > 200 && ahead(54) == 0);
        assert!(behind(124) == 0 && ahead(124) > 200);
    }
}

#[test]
fn lock_hides_belt_and_sun_and_blocks_grab_or_melt() {
    let mut melting = demo(false);
    melting.start_melt();
    melting.toggle_lock();
    assert!(!melting.locked);

    let mut snow = demo(false);
    let body = snow.body.unwrap();
    drop_at(&mut snow, Gear::Hat, body.face.p);
    drop_at(&mut snow, Gear::Scarf(0), body.balls[1].p);
    assert_eq!(snow.items.len(), 2);
    assert!(!snow.belt.is_empty());

    let belt_pt = snow.belt[0].1.p;
    snow.falling.push(Fall::new(snow.belt[0].1, 0., 1.));
    snow.begin(Owner::Mouse, belt_pt);
    snow.toggle_lock();
    assert!(snow.locked);
    assert!(snow.held.is_none());
    assert!(snow.belt.is_empty());
    assert!(snow.falling.is_empty());

    // Blocked while locked: sun melt, grabbing attached scarf, hand tracking.
    snow.shortcut();
    snow.begin(Owner::Mouse, snow.sun().0);
    snow.begin(Owner::Mouse, body.balls[1].p);
    assert!(snow.melt.is_none());
    assert!(snow.held.is_none());
    assert_eq!(snow.items.len(), 2);

    snow.advance(0.05);
    assert!(snow.belt.is_empty());
    snow.paint();
    let split = snow.scene.split as usize;
    assert!(!snow.scene.sprites[..split]
        .iter()
        .any(|v| v[6] == 12. || v[6] == 13.));
    assert_eq!(snow.scene.sprites[split..].len(), 1);
    assert_eq!(snow.scene.sprites[split][6], DEBUG as f32);

    // Body tracking stays active while locked.
    let head_x_before = snow.body.unwrap().balls[2].p.x;
    let mut moved_face = body.face;
    moved_face.p.x += 120.;
    snow.face = Some(moved_face);
    snow.advance(0.1);
    assert!(snow.body.unwrap().balls[2].p.x > head_x_before + 10.);

    // Unlock restores belt and sun icon without losing accessories.
    snow.toggle_lock();
    assert!(!snow.locked && !snow.belt.is_empty() && snow.items.len() == 2);
    snow.paint();
    let split = snow.scene.split as usize;
    assert!(snow.scene.sprites[..split].iter().any(|v| v[6] == 12.));

    // Effect::command("lock") and Effect::command("shortcut") sync over stdin.
    assert_eq!(Effect::shortcut_active(&snow), Some(false));
    snow.command("lock");
    assert!(Effect::locked(&snow));
    snow.command("shortcut");
    assert_eq!(Effect::shortcut_active(&snow), Some(false));
    snow.command("lock");
    assert!(!Effect::locked(&snow));
    snow.command("shortcut");
    assert_eq!(Effect::shortcut_active(&snow), Some(true));
}
