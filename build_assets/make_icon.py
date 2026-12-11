"""Generate clean app icon (.ico) and header logo (.png) using Pillow."""

import os
from PIL import Image, ImageDraw


def _draw_logo(size: int) -> Image.Image:
    img = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    pad = int(size * 0.04)
    radius = int(size * 0.24)
    # Rounded indigo badge background
    draw.rounded_rectangle(
        [pad, pad, size - pad, size - pad],
        radius=radius,
        fill=(79, 70, 229, 255),
        outline=(129, 140, 248, 255),
        width=max(2, size // 36),
    )

    # Camera / sparkle face circle inside
    cx, cy = size // 2, int(size * 0.52)
    r = int(size * 0.29)
    draw.ellipse(
        [cx - r, cy - r, cx + r, cy + r],
        fill=(15, 23, 42, 255),
        outline=(56, 189, 248, 255),
        width=max(2, size // 32),
    )

    # Expressive happy eyes
    er = max(2, int(size * 0.042))
    ex_off = int(size * 0.105)
    ey = cy - int(size * 0.055)
    draw.ellipse([cx - ex_off - er, ey - er, cx - ex_off + er, ey + er], fill=(248, 250, 252, 255))
    draw.ellipse([cx + ex_off - er, ey - er, cx + ex_off + er, ey + er], fill=(248, 250, 252, 255))

    # Playful reaction smile arc
    smile_r = int(size * 0.14)
    draw.arc(
        [cx - smile_r, cy - int(size * 0.04), cx + smile_r, cy + int(size * 0.16)],
        start=15,
        end=165,
        fill=(52, 211, 153, 255),
        width=max(2, size // 24),
    )

    # Top-right live virtual-cam dot
    dot_r = max(3, int(size * 0.075))
    dx, dy = int(size * 0.77), int(size * 0.23)
    draw.ellipse(
        [dx - dot_r, dy - dot_r, dx + dot_r, dy + dot_r],
        fill=(16, 185, 129, 255),
        outline=(236, 253, 245, 255),
        width=max(1, size // 48),
    )
    return img


def generate_assets(out_dir: str) -> tuple[str, str]:
    os.makedirs(out_dir, exist_ok=True)
    ico_path = os.path.join(out_dir, "app.ico")
    logo_path = os.path.join(out_dir, "logo.png")

    base = _draw_logo(256)
    base.save(logo_path, format="PNG")
    base.save(ico_path, format="ICO", sizes=[(256, 256), (128, 128), (64, 64), (48, 48), (32, 32), (16, 16)])
    return ico_path, logo_path


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    ico, png = generate_assets(here)
    print(f"Generated: {ico}, {png}")
