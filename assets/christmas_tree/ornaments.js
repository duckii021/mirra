// Refresh 3D reflections at a lower rate. Motion and picking still run every frame.
export function cacheOrnaments(renderer) {
    const sheet = document.createElement("canvas");
    const ctx = sheet.getContext("2d");
    const cell = 96, radius = 26;
    let columns, limit, updated = -Infinity, now;
    const slots = new Map();

    function refresh() {
        const models = [];
        for (const [style, {x, y}] of slots) {
            models.push({style, x, y, near: true, angle: 0, scale: 1, opacity: 1});
        }
        ctx.clearRect(0, 0, sheet.width, sheet.height);
        if (!renderer.draw(ctx, models, radius)) return false;
        updated = now;
        return true;
    }

    return {
        ...renderer,
        invalidateCamera() {
            updated = -Infinity;
            renderer.invalidateCamera();
        },
        beginFrame(time, width, height, ratio, stamp, paint) {
            now = time;
            if (sheet.width !== width || sheet.height !== height || !columns) {
                sheet.width = width;
                sheet.height = height;
                columns = Math.floor(width / cell);
                limit = columns * Math.floor(height / cell);
                slots.clear();
                updated = -Infinity;
            }
            if (now - updated >= 230 || slots.size === 0)
                renderer.beginFrame(now, width, height, 1, stamp, paint);
        },
        draw(target, items, size) {
            let dirty = now - updated >= 230;
            for (const {style} of items) {
                if (slots.has(style)) continue;
                if (slots.size >= limit) return renderer.draw(target, items, size);
                const x = (slots.size % columns + 0.5) * cell;
                const y = (Math.floor(slots.size / columns) + 0.5) * cell;
                slots.set(style, {x, y});
                dirty = true;
            }
            if (dirty && !refresh()) return false;
            for (const item of items) {
                const {x, y} = slots.get(item.style);
                const side = cell * size * item.scale / radius;
                target.save();
                target.globalAlpha *= (item.opacity ?? 1) * (item.near ? 1 : 0.87);
                target.translate(item.x, item.y);
                target.rotate(item.angle);
                target.drawImage(sheet, x-cell/2, y-cell/2, cell, cell, -side/2, -side/2, side, side);
                target.restore();
            }
            return true;
        },
        close() {
            sheet.width = sheet.height = 1;
            slots.clear();
            renderer.close();
        }
    };
}
