use super::*;
use crate::tracking::Detection;

fn person(flip: bool) -> Tree {
    let mut tree = Tree::new((1280, 720), flip);
    let mut pixels = vec![0.; MASK_W * MASK_H];
    for y in 18..138 {
        pixels[y * MASK_W + 40..y * MASK_W + 120].fill(1.);
    }
    pixels[170..184].fill(1.);
    tree.target = Profile::detect(&mut tree.scene, MASK_W, MASK_H, &pixels);
    tree.advance(0.033);
    tree
}

#[test]
fn profile_tracks_mirror_and_excludes_noise() {
    for flip in [true, false] {
        let tree = person(flip);
        let (x, _) = tree.body.as_ref().unwrap().section(270.);
        assert!((x - tree.scene.map([80. / 256., 0.5, 0.]).x).abs() < 1.);
        assert_eq!(
            tree.scene.mask.iter().filter(|&&v| v == 255).count(),
            80 * 120
        );
        assert!(!tree.bulbs.is_empty());
    }
}

#[test]
fn wrap_regrabs_and_cancels_on_lost_tracking() {
    let mut tree = person(false);
    let p = tree.lanes[2].item.p;
    tree.begin(Owner::Hand(1), p);
    tree.motion(Owner::Hand(1), Point::new(400., 300.));
    tree.finish(true);
    tree.advance(0.033);
    let h = &tree.hanging[0];
    assert!(h.item.style >= TINSEL);
    let (p, _) = h
        .wrap(tree.body.as_ref().unwrap(), &tree.scene, tree.yaw)
        .find(|(_, depth)| *depth >= 0.)
        .unwrap();
    tree.begin(Owner::Mouse, p);
    assert!(tree.hanging.is_empty());
    tree.finish(false);
    assert_eq!(tree.hanging.len(), 1);
    tree.missing = 1.;
    tree.advance(0.033);
    assert!(tree.body.is_none() && tree.bulbs.is_empty());
}

fn gesture(p: Point, closed: bool) -> Detection {
    let mut world = vec![[0.; 3]; 21];
    world[9] = [0., 1., 0.];
    if closed {
        for i in [4, 8, 12, 16, 20] {
            world[i] = [0., 1., -1.]
        }
    }
    Detection {
        landmarks: vec![vec![[p.x / 1280., p.y / 720., 0.]; 21]],
        world: vec![world],
        ..Default::default()
    }
}

#[test]
fn pinch_release_and_lost_owner() {
    let mut tree = person(false);
    let p = tree.lanes[1].item.p;
    tree.track(&gesture(p, true));
    tree.expire_hands(0.65);
    assert!(tree.drag.is_none() && !tree.lanes[1].taken);
    for pos in [p, Point::new(220., 240.), Point::new(400., 300.)] {
        tree.track(&gesture(pos, true));
        tree.expire_hands(0.07);
    }
    let open = gesture(Point::new(410., 305.), false);
    tree.track(&open);
    assert!(tree.drag.is_some());
    tree.track(&open);
    assert_eq!(tree.hanging.len(), 1);
    assert!(tree.drag.is_none());
    tree.advance(0.033);
    tree.paint();
    let split = tree.scene.split as usize;
    assert!(tree.scene.sprites[split..].iter().any(|v| v[6] == -4.));
    assert!(tree.scene.sprites[..split].iter().all(|v| v[6] > -4.));
}

#[test]
fn switch_and_rotation_do_not_destroy_tree() {
    let mut tree = person(true);
    tree.begin(Owner::Keyboard, Point::new(600., 300.));
    tree.motion(Owner::Keyboard, Point::new(700., 300.));
    tree.finish(true);
    assert!(tree.yaw > 0.);
    tree.begin(Owner::Mouse, tree.scene.switch().0);
    tree.finish(true);
    for _ in 0..90 {
        tree.advance(0.033)
    }
    tree.paint();
    assert!(tree.dark && tree.scene.sprites.iter().any(|v| v[6] == 63. && v[11] > 0.));
}

#[test]
fn mode_sets_only_required_detectors() {
    let c = crate::parse(
        "--mode christmas_tree --tracking all"
            .split_whitespace()
            .map(String::from),
    )
    .unwrap();
    assert_eq!(c.tracking, vec![Kind::Hands, Kind::Pose, Kind::Mask]);
    assert!(crate::parse("--mode missing".split_whitespace().map(String::from)).is_err());
}

#[test]
fn switch_requires_a_continuous_pinch_and_only_fires_once() {
    let mut tree = person(false);
    let p = tree.scene.switch().0;
    let closed = gesture(p, true);
    tree.track(&closed);
    tree.time += 0.08;
    tree.track(&closed);
    tree.paint();
    let split = tree.scene.split as usize;
    assert!(tree.scene.sprites[split..]
        .iter()
        .any(|v| v[6] == DOT as f32 && v[2] == 6.));
    assert!(!tree.scene.sprites[..split]
        .iter()
        .any(|v| v[6] == DOT as f32 && v[2] == 6.));
    tree.time += 0.25;
    tree.track(&closed);
    assert!(!tree.dark && tree.drag.is_none());
    tree.begin(Owner::Hand(0), p);
    tree.time += 0.1;
    tree.motion(Owner::Hand(0), Point::new(p.x - 90., p.y));
    assert!(!tree.dark && tree.drag.is_none());
    tree.begin(Owner::Hand(1), p);
    for i in 1..=10 {
        tree.time += 0.08;
        tree.motion(Owner::Hand(1), p);
        assert_eq!(tree.dark, i >= 4);
    }
    tree.finish(true);
    assert!(tree.dark);
    tree.shortcut();
    assert!(!tree.dark);
}

#[test]
fn night_spill_tracks_visible_lights_and_wave_descends() {
    let mut tree = person(false);
    tree.paint();
    assert!(tree.scene.light.is_empty());
    tree.fade = 1.;
    tree.seconds = 2.;
    let p = Point::new(400., 300.);
    assert!(tree.scene.behind_person(p));
    tree.bulbs = vec![Node { p, z: -1., t: 0.3 }];
    tree.paint();
    let center = 30 * LIGHT_W + 40;
    assert_eq!(tree.scene.light[center], 0);
    tree.bulbs[0].z = 1.;
    tree.paint();
    assert!(tree.scene.light[center] > 25);
    assert_eq!(tree.scene.light[center + 22], 0);
    let t = 1.0 / 0.48;
    let lower = 0.5 / 1.45;
    assert!(light::power(t, 2, 0.) > light::power(t, 2, lower));
    assert!(light::power(t * 1.5, 2, 0.) < light::power(t * 1.5, 2, lower));
    tree.fade = 0.;
    tree.paint();
    assert!(tree.scene.light.is_empty());
}

#[test]
fn baked_tree_ornaments_and_branches_have_separate_regions() {
    let atlas = image::load_from_memory(Mode::ChristmasTree.atlas())
        .unwrap()
        .into_rgba8();
    assert_eq!(atlas.dimensions(), (2048, 2688));
    for tile in (0..TINSEL as u32).chain(61..64) {
        let x = tile % 8 * 256;
        let y = tile / 8 * 256;
        assert!((x..x + 256).any(|i| (y..y + 256).any(|j| atlas.get_pixel(i, j)[3] > 128)));
    }
}

#[test]
fn lock_hides_ui_and_blocks_changes_while_keeping_blinking_lights() {
    let mut tree = person(false);
    // Test daylight lock first: hides lanes and switch.
    tree.toggle_lock();
    assert!(tree.locked);
    tree.paint();
    let split = tree.scene.split as usize;
    assert!(!tree.scene.sprites[..split]
        .iter()
        .any(|v| v[6] == 61. || v[6] == 62.));
    assert!(!tree.scene.sprites[..split]
        .iter()
        .any(|v| v[6] == tree.lanes[0].item.style as f32));
    tree.toggle_lock();
    assert!(!tree.locked);

    // Hang 1 ornament, turn lights on, then lock mid-drag on a lane item.
    let drop_pt = tree.strands[0].iter().find(|n| n.z >= 0.).unwrap().p;
    tree.begin(Owner::Mouse, tree.lanes[1].item.p);
    tree.motion(Owner::Mouse, drop_pt);
    tree.finish(true);
    assert_eq!(tree.hanging.len(), 1);

    tree.shortcut();
    assert!(tree.dark);
    tree.advance(0.6);

    tree.begin(Owner::Hand(0), tree.lanes[3].item.p);
    tree.falling.push((tree.lanes[3].item, 0.));
    let yaw_before = tree.yaw;
    let secs_before = tree.seconds;

    tree.toggle_lock();
    assert!(tree.locked);
    assert!(tree.drag.is_none());
    assert!(tree.falling.is_empty());
    assert!(tree.controls.hands.0.iter().all(Option::is_none));
    assert_eq!(tree.hanging.len(), 1);

    // Blocked while locked: light toggle, tree rotation, hand grab, switch press.
    tree.shortcut();
    tree.begin(Owner::Mouse, tree.scene.switch().0);
    tree.finish(true);
    tree.begin(Owner::Mouse, Point::new(600., 300.));
    tree.motion(Owner::Mouse, Point::new(760., 300.));
    tree.finish(true);
    tree.track(&gesture(tree.lanes[0].item.p, true));
    assert!(tree.dark);
    assert_eq!(tree.yaw, yaw_before);
    assert!(tree.drag.is_none());
    assert_eq!(tree.hanging.len(), 1);

    // Twinkling clock and night bulbs continue advancing while locked; only DEBUG hint renders.
    tree.advance(0.1);
    assert!(tree.seconds > secs_before);
    tree.paint();
    let split = tree.scene.split as usize;
    assert!(!tree.scene.sprites[..split]
        .iter()
        .any(|v| v[6] == 61. || v[6] == 62.));
    assert!(tree.scene.sprites[..split].iter().any(|v| v[6] == 63.));
    assert_eq!(tree.scene.sprites[split..].len(), 1);
    assert_eq!(tree.scene.sprites[split][6], DEBUG as f32);

    // Unlock restores switch tile while preserving tree ornaments and lights.
    tree.toggle_lock();
    tree.paint();
    let split = tree.scene.split as usize;
    assert!(tree.scene.sprites[..split].iter().any(|v| v[6] == 62.));
    assert!(tree.dark && tree.hanging.len() == 1);

    // Effect::command("lock") and Effect::command("shortcut") sync over stdin.
    assert_eq!(Effect::shortcut_active(&tree), Some(true));
    tree.command("shortcut");
    assert_eq!(Effect::shortcut_active(&tree), Some(false));
    tree.command("lock");
    assert!(Effect::locked(&tree));
    tree.command("shortcut");
    assert_eq!(Effect::shortcut_active(&tree), Some(false));
    tree.command("lock");
    assert!(!Effect::locked(&tree));
}
