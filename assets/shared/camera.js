// Decode in parallel with rendering. Keep at most one pending bitmap.
let token, busy = false, pending;
function deliver(packet) {
    busy = true;
    self.postMessage(packet, [packet.bitmap, packet.mask.buffer]);
}
self.onmessage = ({data}) => {
    if (data === true) {
        busy = false;
        if (pending) deliver(pending);
        pending = null;
    } else {
        token = data;
        pump();
    }
};

async function pump() {
    try {
        const read = () => fetch("/live", {headers: {"X-Mirra": token}});
        let next = read();
        while (true) {
            const response = await next;
            if (!response.ok) throw new Error();
            const buffer = await response.arrayBuffer();
            next = read();
            const lengths = new DataView(buffer);
            const metaEnd = 8 + lengths.getUint32(0, true);
            const imageStart = metaEnd + lengths.getUint32(4, true);
            const data = JSON.parse(new TextDecoder().decode(new Uint8Array(buffer, 8, metaEnd - 8)));
            const mask = new Uint8Array(buffer, metaEnd, imageStart - metaEnd);
            const bitmap = await createImageBitmap(new Blob([new Uint8Array(buffer, imageStart)], {type:"image/jpeg"}));
            const packet = {bitmap, data, mask};
            if (busy) {
                pending?.bitmap.close();
                pending = packet;
            } else deliver(packet);
        }
    } catch {
        self.postMessage(null);
    }
}
