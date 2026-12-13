// The body outline moves every frame. Rasterize the original needle paths once,
// then rotate small clusters along each current strand instead of stroking
// thousands of tiny line segments whenever a single landmark changes.
const variants = 12;
const cell = 112;
const spacing = 21;

function makeSheet(paint, strands) {
    const sheet = document.createElement("canvas");
    sheet.width = variants * cell;
    sheet.height = 2 * strands.length * cell;
    const ctx = sheet.getContext("2d");
    for (let row = 0; row < strands.length * 2; row++) {
        const front = row >= strands.length;
        const index = row % strands.length;
        const depth = front ? 1 : -1;
        const points = [];
        for (let i = 0; i < variants; i++) {
            const x = (i + 0.5) * cell, y = (row + 0.5) * cell;
            // Separate clusters by putting each connecting segment on the other side.
            points.push({x: x - spacing / 2, y, depth}, {x, y, depth},
                        {x: x + spacing / 2, y, depth}, {x, y, depth: -2 * depth});
        }
        paint(ctx, points, front, 20 * strands[index].width, index);
    }
    return sheet;
}

export function branches(paint) {
    let sheet;
    return {
        draw(ctx, tree, front, ratio) {
            if (!tree.garland.length) return;
            const strands = tree.garlandStrands;
            sheet ??= makeSheet(paint, strands);
            const scale = tree.garlandThickness / 20;
            ctx.save();
            for (let index = strands.length - 1; index >= 0; index--) {
                const {points, width} = strands[index];
                const row = index + (front ? strands.length : 0);
                const step = spacing * scale * width;
                for (let i = 1; i < points.length; i++) {
                    const a = points[i - 1], b = points[i];
                    if ((a.depth + b.depth >= 0) !== front) continue;
                    const dx = b.x - a.x, dy = b.y - a.y;
                    const length = Math.hypot(dx, dy);
                    if (length < 0.3) continue;
                    const count = Math.min(6, Math.ceil(length / step));
                    const x = dx / length * scale * ratio, y = dy / length * scale * ratio;
                    for (let j = 0; j < count; j++) {
                        const t = (j + 0.5) / count;
                        ctx.setTransform(x, y, -y, x, (a.x + t * dx) * ratio, (a.y + t * dy) * ratio);
                        ctx.drawImage(sheet, ((i * 7 + j * 5 + index * 3) % variants) * cell, row * cell,
                                      cell, cell, -cell / 2, -cell / 2, cell, cell);
                    }
                }
            }
            ctx.restore();
        },
        close() { sheet = null; }
    };
}
