import {installDebug} from "./debug.js";

const config = new URLSearchParams(location.search);
const width = Number(config.get("width"));
const height = Number(config.get("height"));

window.mirraMirror = config.get("mirror") === "1";

const video = document.querySelector("#cam");
const canvas = document.querySelector("#c");
const token = location.hash.slice(1);
const virtual = config.get("vcam") === "1";
window.mirraVirtual = virtual;
const debug = installDebug(video, canvas, virtual);
window.mirraDraw = debug.draw;
window.mirraRefresh = debug.refresh;
if (virtual) {
    canvas.getContext("2d", {alpha: false, willReadFrequently: true});
    let fresh = false;
    window.mirraOutput = () => { fresh = true; };
    window.mirraFrame = () => {
        if (!fresh) return null;
        fresh = false;
        const jpeg = canvas.toDataURL("image/jpeg", 0.89);
        debug.exportFrame();
        return jpeg;
    };
}

// The worker decodes camera frames while the previous frame is displayed.
video.width = video.videoWidth = Math.min(width, 1280);
video.height = video.videoHeight = Math.round(height * video.width / width);
video.currentTime = video.readyState = 0;
// Keep one CPU-backed surface. Importing every bitmap into the GPU canvas
// retains substantially more memory on Windows at 60 FPS.
const input = video.getContext("2d", {alpha: false, willReadFrequently: true});
window.mirraCamera = () => new Promise((resolve, reject) => {
    const reader = new Worker("/camera.js");
    const failed = () => {
        window.mirraError = "Mất kết nối camera";
        reject(new Error(window.mirraError));
        reader.terminate();
    };
    reader.onerror = failed;
    reader.onmessage = ({data: packet}) => {
        if (!packet) return failed();
        const {bitmap, data, mask} = packet;
        input.drawImage(bitmap, 0, 0, video.width, video.height);
        bitmap.close();
        debug.input(data);
        video.currentTime = performance.now() / 1000;
        video.readyState = 4;
        window.mirraReady = true;
        reader.postMessage(true);
        window.mirraTracking?.(data, mask);
        // Draw the newest preview immediately. The animation loop still handles
        // idle effects and frames arriving just before the next 30 FPS slot.
        window.mirraNow?.();
        resolve();
    };
    reader.postMessage(token);
});
