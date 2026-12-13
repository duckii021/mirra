// Map the camera-space mask through the same centered crop as the live image.
export function connectTracking({camera, canvas, mirror, onHands, onPose, onMask, onFace}) {
    let seq, lastMask, lastPose, lastFace;
    const points = values => values.map(([x, y, z, visibility]) => ({x, y, z, visibility}));
    const data = new Float32Array(256 * 144);
    window.mirraTracking = (sample, mask) => {
        if (sample.error) {
            window.mirraError = "Không khởi động được nhận diện. Hãy kiểm tra thư mục models.";
            return;
        }
        if (sample.seq && seq !== sample.seq) {
            seq = sample.seq;
            onHands(sample.hands.map(h => ({
                side: h.side, points: points(h.points), world: points(h.world)
            })));
        }
        if (onFace && sample.faceId !== lastFace) {
            lastFace = sample.faceId;
            onFace(points(sample.face));
        }
        if (sample.poseId !== lastPose) {
            lastPose = sample.poseId;
            onPose(points(sample.pose));
        }
        if (sample.mask === lastMask || !mask.length) return;
        lastMask = sample.mask;
        const ratio = (canvas.clientWidth / canvas.clientHeight) / (camera.width / camera.height);
        const width = 256 * Math.min(1, ratio);
        const height = 144 * Math.min(1, 1 / ratio);
        for (let y = 0; y < 144; y++) {
            const row = Math.floor(72 + ((y + 0.5) / 144 - 0.5) * height) * 256;
            for (let x = 0; x < 256; x++) {
                const col = Math.floor(128 + ((x + 0.5) / 256 - 0.5) * width);
                data[y * 256 + x] = mask[row + (mirror ? 255 - col : col)] / 255;
            }
        }
        onMask({data, width: 256, height: 144});
    };
    return () => { delete window.mirraTracking; };
}
