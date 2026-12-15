"""Optional development tool. Bake bundled Christmas Tree artwork using Playwright and Edge."""
import base64
from pathlib import Path

from playwright.sync_api import sync_playwright

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "native/src/modes/tree/atlas.png"
EXPORTS = {
    "ChristmasTree-CShp-9p6.js": ";export {r0, Ve, m0};",
    "branches.js": ";export {makeSheet};",
}


def serve(route, mode_id="christmas_tree", exports=EXPORTS):
    url = route.request.url
    if not url.startswith("http://localhost:8989/"):
        return route.abort()
    path = url.split("/", 3)[3]
    if not path:
        return route.fulfill(content_type="text/html", body="<body></body>")
    for mode in (mode_id, "shared"):
        root = ROOT / "assets" / mode
        file = (root / path).resolve()
        if file.is_relative_to(root) and file.is_file() and file.suffix == ".js":
            return route.fulfill(content_type="text/javascript",
                                 body=file.read_text("utf8") + exports.get(file.name, ""))
    route.abort()


RENDER = """
async () => {
    const {r0, Ve, m0} = await import('/assets/ChristmasTree-CShp-9p6.js');
    const {O:styles, i:isTinsel} = await import('/assets/tinsel-3W2SVCva.js');
    const {makeSheet} = await import('/branches.js');
    const {createOrnamentRenderer} = await import('/assets/ornamentRenderer-BV3cBkjN.js');
    const canvas = document.createElement('canvas');
    canvas.width = 2048;
    canvas.height = 2688;
    const c = canvas.getContext('2d');
    const e = document.createElement('canvas');
    const gl = e.getContext('webgl2',{alpha:true,antialias:true,preserveDrawingBuffer:true});
    const renderer = createOrnamentRenderer(e, gl, false);
    // Limit each WebGL pass to 1024px. The web renderer silently downsamples
    // frames larger than 1200px, even for offline artwork.
    const batch = document.createElement('canvas');
    batch.width = batch.height = 1024;
    const ctx = batch.getContext('2d');
    renderer.beginFrame(1000,1024,1024,1,1,(ctx,w,h)=>{
        const sky = ctx.createLinearGradient(0,0,0,h);
        sky.addColorStop(0,'#f6f5ef');
        sky.addColorStop(.55,'#9d9284');
        sky.addColorStop(1,'#252431');
        ctx.fillStyle=sky;
        ctx.fillRect(0,0,w,h);
    });
    for(let start=0;start<64;start+=16){
        ctx.clearRect(0,0,1024,1024);
        const items=[];
        for(let i=0;i<16;i++){
            const style=start+i;
            if(style<styles.length && !isTinsel(style))
                items.push({style,x:i%4*256+128,y:(i>>2)*256+128,angle:0,near:true,opacity:1,scale:1});
        }
        if (!renderer.draw(ctx, items, 68)) throw Error('ornaments failed');
        if (start===48 && !renderer.drawCrown(ctx,896,896,92,1)) throw Error('star failed');
        for(let i=0;i<16;i++){
            const tile=start+i;
            c.drawImage(batch,i%4*256,(i>>2)*256,256,256,tile%8*256,(tile>>3)*256,256,256);
        }
    }
    renderer.close();
    const sheet = makeSheet(r0,[{width:1},{width:.97},{width:.94}]);
    for (let i=0;i<72;i++)
        c.drawImage(sheet,(i%12)*112,Math.floor(i/12)*112,112,112,i%16*128,2048+(i>>4)*128,128,128);
    for (const d of [0,1]){
        const box=Ve(1280,720);
        c.save();
        c.translate((5+d)*256+128-68,7*256+128-104);
        c.scale(208/box.height,208/box.height);
        c.translate(-box.x,-box.y);
        m0(c,1280,720,{darkness:d,lever:d,roomOn:!d},false);
        c.restore();
    }
    return canvas.toDataURL().split(',')[1];
}
"""


def main():
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="msedge", args=[
            "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"])
        page = browser.new_page()
        page.route("**/*", lambda route: serve(route))
        page.on("console", lambda msg: print(msg.text))
        page.goto("http://localhost:8989/")
        data = page.evaluate(RENDER)
        OUTPUT.parent.mkdir(parents=True, exist_ok=True)
        OUTPUT.write_bytes(base64.b64decode(data))
        browser.close()


if __name__ == "__main__":
    main()
