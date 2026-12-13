import assert from "node:assert/strict";
import {HandControl, TwoHands, gathered} from "../../assets/shared/hand.js";
import {c as Tree} from "../../assets/shared/assets/tinsel-3W2SVCva.js";

// Five fingertips facing the camera. Distances are in metres, as in MediaPipe.
function joints(open = false) {
    const hand = Array.from({length: 21}, () => ({x: 0, y: 0, z: 0}));
    hand[0].y = 0.08;
    for (const [i, id] of [4, 8, 12, 16, 20].entries()) {
        const dx = i - 2;
        hand[id - 3].x = dx * 0.022;
        hand[id] = {x: dx * (open ? 0.044 : 0.01), y: Math.abs(dx) * 0.005, z: -0.065};
    }
    return hand;
}

function sample(hand, x, y, time, open = false) {
    const world = joints(open);
    const screen = world.map(p => ({x: x + p.x * 900, y: y + p.y * 900}));
    hand.update(screen, time, world);
}

assert.equal(gathered(joints()), true);
assert.equal(gathered(joints(true)), false);
assert.equal(gathered([]), false);
const two = joints(true);
two[4] = {...two[8]};
assert.equal(gathered(two), false);
const fist = joints();
for (const i of [4, 8, 12, 16, 20]) fist[i] = {x: 0, y: 0.03, z: -0.01};
assert.equal(gathered(fist), false);
const outlier = joints();
outlier[20].x = 0.05;
assert.equal(gathered(outlier), false);
assert.equal(gathered(outlier, true), true);

for (const side of [-1, 1]) {
    const tree = new Tree(() => false);
    tree.resize(960, 540);
    const item = tree.laneViews()[side === -1 ? 2 : 8];
    const x = item.x - side * 72;
    const y = item.y;
    const cursor = {style: {}, dataset: {}};
    const halo = {style: {}};
    const releases = [];
    let busy = false;
    const hand = new HandControl(tree, {
        busy: () => busy,
        lightsOn: () => true,
        switchHeld: () => false,
        begin: point => tree.begin(point),
        move: point => tree.move(point, 0.05),
        end: commit => {
            if (tree.grabbed) releases.push(commit);
            tree.release(commit);
        }
    }, cursor, halo);

    sample(hand, x, y, 10, true);
    hand.tick(20);
    assert.equal(halo.hidden, false);
    assert.equal(cursor.dataset.state, "open");
    assert.equal(tree.grabbed, false);

    // Start pinching in empty space, then approach from inside the frame.
    sample(hand, 480, y, 210);
    assert.equal(tree.grabbed, false);
    sample(hand, x, y, 420);
    assert.equal(tree.grab.style, item.style);
    hand.tick(430);
    assert.equal(cursor.dataset.state, "held");
    hand.tick(850);
    assert.equal(cursor.dataset.state, "missing");
    assert.equal(tree.grabbed, true);
    sample(hand, 450, y, 900);
    assert.equal(tree.grab.point.x, 450);

    // A bad detection alone does not release the item.
    sample(hand, 460, y, 950, true);
    sample(hand, 465, y, 1000);
    assert.equal(tree.grabbed, true);
    sample(hand, 470, y, 1050, true);
    sample(hand, 470, y, 1100, true);
    assert.deepEqual(releases, [true]);

    const next = tree.laneViews().find(v => v.opacity > 0.8);
    sample(hand, next.x, next.y, 1400);
    assert.equal(tree.grabbed, true);
    hand.tick(2050);
    assert.deepEqual(releases, [true, false]);
    assert.equal(cursor.hidden, true);
    busy = true;
    sample(hand, next.x, next.y, 2120);
    assert.equal(tree.grabbed, false);
}

function pointer(side, point, open) {
    const world = joints(open);
    return {side, world, points: world.map(p => ({x: point.x + p.x * 900, y: point.y + p.y * 900}))};
}

function node() {
    return {dataset: {}, style: {}, cloneNode: node, removeAttribute() {}, after() {}};
}

for (const side of ["Left", "Right"]) {
    const tree = new Tree(() => false);
    tree.resize(960, 540);
    const item = tree.laneViews()[side === "Left" ? 2 : 8];
    const other = pointer(side === "Left" ? "Right" : "Left", {x: 480, y: 300}, true);
    const releases = [];
    const pair = new TwoHands(tree, {
        busy: () => false, lightsOn: () => true, switchHeld: () => false,
        begin: point => tree.begin(point),
        move: point => tree.move(point, 0.05),
        end: ok => { releases.push(ok); tree.release(ok); }
    }, node(), node());
    const open = pointer(side, item, true);
    pair.update([other, open], 10);
    pair.tick(15);
    assert.ok(pair.controls.every(c => !c.cursor.hidden));
    pair.update([pointer(side, item, false), other], 50);
    assert.equal(tree.grab.style, item.style);
    pair.update([other], 100);
    pair.update([other], 150);
    pair.tick(160);
    assert.equal(tree.grabbed, true);
    pair.update([other, open], 200);
    pair.update([open, other], 240);
    assert.deepEqual(releases, [true]);
}

// Body and hand inference finish at different times. Neither should block the other.
import {connectTracking} from "../../assets/shared/tracking.js";
globalThis.window = {};
const events = [];
const disconnect = connectTracking({
    onHands: hands => events.push(hands.length),
    onFace: points => events.push(points.length),
    onPose: () => events.push("pose")
});
const hands = ["Left", "Right"].map(side => ({side, points: [], world: []}));
window.mirraTracking({seq: 1, hands}, []);
window.mirraTracking({seq: 1, hands, poseId: 1, pose: []}, []);
window.mirraTracking({seq: 2, hands: [], poseId: 1, pose: []}, []);
const face = Array.from({length: 478}, () => [0.5, 0.2, 0, 1]);
for (const [faceId, values] of [[1, face], [1, face], [2, []]]) {
    window.mirraTracking({seq: 2, hands: [], poseId: 1, faceId, face: values}, []);
}
assert.deepEqual(events, [2, "pose", 0, 478, 0]);
disconnect();

import {installDebug} from "../../assets/shared/debug.js";
const panel = {hidden: true};
const button = {setAttribute() {}, blur() {}};
let keydown, refresh;
globalThis.document = {querySelector: selector => selector === "#stats" ? panel : button};
window.addEventListener = (_, fn) => { keydown = fn; };
globalThis.setInterval = fn => { refresh = fn; };
const video = {currentTime: 1, width: 640, height: 360};
const debug = installDebug(video, video, true);
keydown({key: "D"});
keydown({key: "d", repeat: true});
assert.equal(panel.hidden, false);
debug.input({frame: 1, seq: 10, hands});
debug.draw();
debug.exportFrame();
refresh();
assert.match(panel.textContent, /2 tay/);
assert.match(panel.textContent, /JPEG/);
button.onclick();
assert.equal(panel.hidden, true);

// Moving the body invalidates projected points, but not the needle artwork.
import {branches} from "../../assets/christmas_tree/branches.js";
let paints = 0, draws = 0;
document.createElement = () => ({getContext: () => ({})});
const ctx = {save() {}, restore() {}, setTransform() {}, drawImage() { draws++; }};
const renderer = branches(() => paints++);
const strand = {width: 1, points: []};
const tree = {garlandThickness: 20, garlandStrands: [strand], get garland() { return strand.points; }};
for (let i = 0; i < 60; i++) {
    strand.points = [{x: i, y: 0, depth: 1}, {x: i + 8, y: 0, depth: 1}];
    renderer.draw(ctx, tree, true, 1);
    renderer.draw(ctx, tree, false, 1);
}
assert.equal(paints, 2);
assert.equal(draws, 60);
renderer.close();
