// Measure completed work. A display refresh alone is not a rendered camera frame.
export function installDebug(video, canvas, virtual) {
    const button = document.querySelector("#debug button");
    const panel = document.querySelector("#stats");
    let start, timer, frame = 0, base = 0, seq, handCount = 0;
    let drawn, unique, tracked, lastImage, exported, refreshes;

    function reset(now) {
        start = now;
        base = frame;
        drawn = unique = tracked = exported = refreshes = 0;
    }

    reset(performance.now());

    function refresh() {
        const now = performance.now();
        const rate = count => (count * 1000 / (now - start)).toFixed(1).padStart(5);
        const rows = [
            virtual ? "CAMERA ẢO" : "XEM TRƯỚC",
            `Camera     ${rate(frame - base)} FPS`,
            `Hình mới   ${rate(unique)} FPS`,
            `Vẽ cảnh    ${rate(drawn)} FPS`,
            `WebEngine  ${rate(refreshes)} Hz`,
            `Theo tay   ${rate(tracked)} Hz · ${handCount} tay`,
            `Ảnh vào    ${video.width} × ${video.height}`,
            `Khung vẽ   ${canvas.width} × ${canvas.height}`
        ];
        if (virtual) rows.push(`Xuất JPEG  ${rate(exported)} FPS`);
        panel.textContent = rows.join("\n");
        reset(now);
    }

    function toggle() {
        panel.hidden = !panel.hidden;
        button.setAttribute("aria-expanded", String(!panel.hidden));
        clearInterval(timer);
        if (panel.hidden) return;
        panel.textContent = "Đang đo…";
        reset(performance.now());
        timer = setInterval(refresh, 1000);
    }

    button.onclick = () => { toggle(); button.blur(); };
    window.addEventListener("keydown", event => {
        if (event.repeat || event.ctrlKey || event.altKey || event.metaKey) return;
        if (event.key.toLowerCase() === "d") toggle();
    });
    return {
        input(data) {
            frame = data.frame ?? frame;
            if (seq !== data.seq) {
                seq = data.seq;
                tracked++;
                handCount = data.hands?.length ?? 0;
            }
        },
        refresh() { refreshes++; },
        draw() {
            drawn++;
            if (video.currentTime !== lastImage) unique++;
            lastImage = video.currentTime;
        },
        exportFrame() { exported++; }
    };
}
