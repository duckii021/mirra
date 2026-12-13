// Screen coordinates are CSS pixels, independent of display scaling.
const distance = (a, b) => Math.hypot(a.x - b.x, a.y - b.y);
const mix = (a, b, t) => ({x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t});

const tips = [4, 8, 12, 16, 20];
const metric = (a, b) => Math.hypot(a.x - b.x, a.y - b.y, a.z - b.z);
const center = points => points.reduce((a, b, i) => mix(a, b, 1 / (i + 1)));

// A hand aimed at the lens is foreshortened in the image. Measure the cluster
// relative to the palm in world space and reject fingers folded into a fist.
export function gathered(world, holding = false) {
    if (world?.length !== 21 || !world.every(p => p &&
        [p.x, p.y, p.z].every(Number.isFinite))) return false;
    const palm = Math.max(metric(world[0], world[9]), metric(world[5], world[17]));
    if (palm < 1e-5) return false;
    const ends = tips.map(i => world[i]);
    const mid = center(ends);
    mid.z = ends.reduce((sum, p) => sum + p.z, 0) / ends.length;
    const radii = ends.map(p => metric(p, mid) / palm);
    const spread = radii.reduce((a, b) => a + b, 0) / ends.length;
    if (spread > (holding ? 0.46 : 0.33) || Math.max(...radii) > (holding ? 0.73 : 0.54)) return false;
    // A fingertip near its own knuckle is curled. Allow one occluded finger.
    const extended = [8, 12, 16, 20].filter(i =>
        metric(world[i], world[i - 3]) > palm * (holding ? 0.32 : 0.42));
    return extended.length >= 3 && metric(mid, world[0]) > palm * (holding ? 0.83 : 1.0);
}

export function nearestItem(tree, point) {
    const horizontal = tree.width > tree.height;
    let best = null;
    let score = Infinity;
    for (const item of tree.laneViews()) {
        if (item.opacity < 0.55) continue;
        // Reach inward from the edge, keeping adjacent items distinct along the belt.
        const size = tree.ornamentRadius;
        const reach = Math.min(size * 3.4, Math.min(tree.width, tree.height) * 0.2);
        const along = size * 1.35 + 5;
        const dx = (point.x - item.x) / (horizontal ? reach : along);
        const dy = (point.y - item.y) / (horizontal ? along : reach);
        const d = dx * dx + dy * dy;
        if (d <= 1 && d < score) {
            best = item;
            score = d;
        }
    }
    return best;
}

export class HandControl {
    constructor(tree, actions, cursor, halo) {
        this.tree = tree;
        this.actions = actions;
        this.cursor = cursor;
        this.halo = halo;
        this.reset();
    }

    reset() {
        this.point = this.openAt = null;
        this.closed = false;
        this.last = -Infinity;
        this.cursor.hidden = this.halo.hidden = true;
    }

    update(points, time, world, passive = false) {
        const {tree, actions} = this;
        if (actions.busy() || time <= this.last) return;
        const ends = tips.map(i => points[i]);
        if (!ends.every(p => p && Number.isFinite(p.x) && Number.isFinite(p.y)) ||
            world?.length !== 21) return;
        const mid = center(ends);
        // Smooth small tremors, but follow large motions and reacquisition quickly.
        const previous = this.point;
        const smooth = previous && time - this.last < 170;
        this.point = smooth ? mix(previous, mid, distance(previous, mid) < 12 ? 0.48 : 0.82) : mid;
        this.last = time;
        if (passive) return;
        const pinch = gathered(world, this.closed);
        tree.setTrackedHand(points, pinch);
        if (!pinch) {
            // A single bad landmark sample must not drop an ornament.
            if (this.closed && !this.openAt) {
                this.openAt = previous || this.point;
                return;
            }
            if (this.closed) {
                actions.move(this.openAt, time);
                // Clear the hand mask before checking the intended drop point.
                tree.setTrackedHand([], false);
                actions.end(true);
            }
            this.closed = false;
            this.openAt = null;
            return;
        }
        this.openAt = null;
        const item = this.target();
        if (!this.closed) {
            actions.begin(item || this.point, time);
        } else if (item) {
            // The pinch started between items, or on the body while rotating.
            actions.end(false);
            actions.begin(item, time);
        } else {
            actions.move(this.point, time);
        }
        this.closed = true;
    }

    target() {
        if (!this.actions.lightsOn() || this.actions.switchHeld() || this.tree.grab?.type === "ornament") return null;
        return nearestItem(this.tree, this.point);
    }

    tick(now, passive = false) {
        if (!this.point) return;
        if (this.actions.busy()) {
            this.reset();
            return;
        }
        const age = now - this.last;
        if (age > (this.closed ? 620 : 280)) {
            if (this.closed) this.actions.end(false);
            if (!passive) this.tree.setTrackedHand([]);
            this.reset();
            return;
        }
        const item = this.target();
        this.halo.hidden = !item;
        if (item) {
            const radius = this.tree.ornamentRadius * item.scale + 8;
            this.halo.style.width = this.halo.style.height = 2 * radius + "px";
            this.place(this.halo, item);
        }
        this.cursor.hidden = false;
        this.cursor.dataset.state = age > 280 ? "missing" : !passive && this.tree.grab?.type === "ornament"
            ? "held" : this.closed ? "pinch" : "open";
        this.place(this.cursor, this.point);
    }

    place(element, point) {
        element.style.transform = `translate3d(${point.x}px,${point.y}px,0) translate(-50%,-50%)`;
    }
}

function duplicate(node) {
    const copy = node.cloneNode(false);
    copy.removeAttribute("id");
    node.after(copy);
    return copy;
}

// The tree has a single drag target. Track two pointers, but only the hand
// that started a drag may move or release it, even if detection order flips.
export class TwoHands {
    constructor(tree, actions, cursor, halo) {
        this.tree = tree;
        this.actions = actions;
        this.controls = [
            new HandControl(tree, actions, cursor, halo),
            new HandControl(tree, actions, duplicate(cursor), duplicate(halo))
        ];
        this.reset();
    }

    reset() {
        this.owner = this.active = null;
        for (const control of this.controls) control.reset();
    }

    update(hands, now) {
        if (!hands.length || this.actions.busy()) return;
        const [a, b] = this.controls;
        const span = Math.min(this.tree.width, this.tree.height);
        const cost = (control, hand) => {
            if (!hand) return 0;
            if (!control.point) return 0.65;
            const mismatch = control.side && hand.side && control.side !== hand.side;
            return distance(control.wrist, hand.points[0]) / span + (mismatch ? 0.45 : 0);
        };
        const [first, second] = hands;
        const swap = cost(a, first) + cost(b, second) > cost(b, first) + cost(a, second);
        const pairs = (swap ? [b, a] : [a, b]).slice(0, hands.length);
        let active = this.owner;
        if (!active) {
            // Prefer a pinch by an ornament over an incidental pinch in space.
            let best = -1;
            hands.forEach(({points, world}, i) => {
                const score = gathered(world) ? (nearestItem(this.tree, center(tips.map(k => points[k]))) ? 2 : 1) : 0;
                if (score > best) {
                    best = score;
                    active = pairs[i];
                }
            });
        }
        hands.forEach(({points, world, side}, i) => {
            const control = pairs[i];
            control.wrist = points[0];
            control.side = side;
            control.update(points, now, world, control !== active);
        });
        this.active = active;
        this.owner = active.closed ? active : null;
    }

    tick(now) {
        for (const control of this.controls) control.tick(now, control !== this.active);
        if (!this.owner?.closed) this.owner = null;
    }
}
