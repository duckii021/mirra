"""Bake Snowman textures and branch attachment geometry from the bundled web mode."""
import base64

from playwright.sync_api import sync_playwright

from build_tree_atlas import ROOT, serve

OUTPUT = ROOT / "native/src/modes/snowman"
EXPORTS = {"Snowman-C_wjyd0A.js": ";export {Je, Qe, za, Un};"}
RENDER = """
async () => {
    const {Je, Qe, za, Un} = await import('/assets/Snowman-C_wjyd0A.js');
    const {createItemRenderer} = await import('/assets/items3D-Cd8bkkQ3.js');
    const sheet = document.createElement('canvas');
    // Same layout as render.wgsl: 8x8 loose items, then 4x4 close-ups.
    sheet.width=2048;
    sheet.height=4096;
    const c=sheet.getContext('2d');
    const model=document.createElement('canvas');
    const renderer=createItemRenderer(model,model.getContext('webgl2',{
        alpha:true,antialias:true,preserveDrawingBuffer:true
    }));
    const x=i=>i<160 ? i%8*256 : (i-160)%4*512;
    const y=i=>i<160 ? (i>>3)*256 : 2048+((i-160)>>2)*512;
    const scratch=document.createElement('canvas');
    scratch.width=scratch.height=512;
    const drawing=scratch.getContext('2d');

    function add(tile,kind,variant=0){
        // Crop the empty margin on headgear. Match draw_item's physical scale.
        const radius=tile<160?184:(kind==='earmuffs'?304:256);
        const item={x:256,y:256,radius,kind,variant,angle:0,turn:0,pitch:.14};
        drawing.clearRect(0,0,512,512);
        if(kind==='cigarette'||kind==='antlers') Qe(drawing,[item]);
        else if(!renderer.draw(drawing,[item],512,512,1,null)) throw Error('WebGL failed');
        const size=tile>=160?512:256;
        c.drawImage(scratch,x(tile),y(tile),size,size);
    }
    const types=['hat','coal','button','earmuffs','broom','cap','santaHat','cigarette',
                 'antlers','snowball','carrot'];
    types.forEach((kind,i)=>add(i,kind));
    ['hat','cap','santaHat','earmuffs','antlers'].forEach((kind,i)=>add(171+i,kind));
    // The original renderer supports depth-only snow ellipsoids. A wide, flat
    // ellipsoid at z=0 splits the knitted loop at its sides without cutting off
    // the front knot or tails. Keep both halves for the live snowball layers.
    const hidden={x:-1024,y:-1024,rx:1,ry:1,angle:0};
    const plane={balls:[hidden,hidden,{x:256,y:256,rx:800,ry:800,angle:0}],
                 head:{radii:{z:.001}}};
    const rear=document.createElement('canvas');
    rear.width=rear.height=512;
    const back=rear.getContext('2d');
    for(let i=0;i<9;i++){
        add(16+i,'scarf',i);
        const scarf={x:256,y:100,radius:200,kind:'scarf',variant:i,angle:0,
                     turn:0,pitch:.24,mounted:true};
        back.clearRect(0,0,512,512);
        drawing.clearRect(0,0,512,512);
        if(!renderer.draw(back,[scarf],512,512,1,null) ||
           !renderer.draw(drawing,[scarf],512,512,1,plane)) throw Error('scarf failed');
        back.save();
        back.globalCompositeOperation='destination-out';
        back.drawImage(scratch,0,0);
        back.restore();
        back.clearRect(0,144,512,368); // Remove antialiasing residue from the tails.
        c.drawImage(rear,x(25+i),y(25+i),256,256);
        c.drawImage(scratch,x(162+i),y(162+i));
    }
    for(let i=0;i<8;i++)add(48+i,'mitten',i);
    Un.forEach((b,i)=>add(34+i,'branch',i));
    for(let i=0;i<2;i++)za(c,{x:x(12+i)+128,y:y(12+i)+128,radius:76,haloRadius:118},!!i,i);
    renderer.close();
    c.drawImage(Je(true),x(160),y(160),512,512);
    c.drawImage(Je(false),x(161),y(161),512,512);
    const branches=Un.map(b=>{
        const [x,y]=b.stem.at(-1),[u,v]=b.stem.at(-2);
        return [b.size,x,y,Math.atan2(y-v,x-u)];
    });
    return [sheet.toDataURL().split(',')[1],branches];
}
"""


def scarf_mesh():
    """Join the wavy fabric to the straight piping in the offline model only."""
    source = (ROOT / "assets/snowman/assets/items3D-Cd8bkkQ3.js").read_text("utf8")
    hem = "y:-.208+u*.133+g*.174+k"
    if source.count(hem) != 1:
        raise ValueError("Check the scarf mesh against the current Snowman model")
    # g is the vertical coordinate on each strip. Fade the wave at the seam.
    return source.replace(hem, "y:-.208+u*.133+g*.174+k*(1-g*g)")


def main():
    with sync_playwright() as playwright:
        browser = playwright.chromium.launch(channel="msedge", args=[
            "--use-gl=angle", "--use-angle=swiftshader", "--enable-unsafe-swiftshader"])
        page = browser.new_page()
        page.route("**/*", lambda route: serve(route, "snowman", EXPORTS))
        mesh = scarf_mesh()
        page.route("http://localhost:8989/assets/items3D-Cd8bkkQ3.js",
                   lambda route: route.fulfill(content_type="text/javascript", body=mesh))
        page.on("console", lambda msg: print(msg.text))
        page.goto("http://localhost:8989/")
        data, branches = page.evaluate(RENDER)
        OUTPUT.mkdir(parents=True, exist_ok=True)
        (OUTPUT / "atlas.png").write_bytes(base64.b64decode(data))
        rows = ["    (" + ", ".join(str(round(float(v), 6)) for v in row) + ")," for row in branches]
        (OUTPUT / "branches.in").write_text("[\n" + "\n".join(rows) + "\n]\n", "utf8")
        browser.close()


if __name__ == "__main__":
    main()
