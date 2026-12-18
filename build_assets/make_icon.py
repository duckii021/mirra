"""Generate clean app icon (.ico) and header logo (.png) using Pillow."""

import os
from PIL import Image, ImageDraw


def _draw_logo(size: int) -> Image.Image:
    # Draw at 4x resolution for crisp anti-aliased rings and arcs
    scale = 4
    s = size * scale
    img = Image.new("RGBA", (s, s), (0, 0, 0, 0))
    draw = ImageDraw.Draw(img)

    pad = int(s * 0.05)
    radius = int(s * 0.24)
    # Matte obsidian camera housing with machined aluminum bezel
    draw.rounded_rectangle(
        [pad, pad, s - pad, s - pad],
        radius=radius,
        fill=(20, 22, 26, 255),        # #14161A
        outline=(52, 59, 70, 255),     # #343B46
        width=max(2, s // 34),
    )

    # Subtle inner recessed ring
    in_pad = int(s * 0.095)
    draw.rounded_rectangle(
        [in_pad, in_pad, s - in_pad, s - in_pad],
        radius=int(s * 0.20),
        fill=(14, 16, 19, 255),        # #0E1013
        outline=(37, 42, 50, 255),     # #252A32
        width=max(1, s // 96),
    )

    # Multi-ring optical lens barrel
    cx, cy = s // 2, int(s * 0.51)

    outer_r = int(s * 0.305)
    draw.ellipse(
        [cx - outer_r, cy - outer_r, cx + outer_r, cy + outer_r],
        fill=(24, 27, 32, 255),
        outline=(52, 59, 70, 255),     # #343B46
        width=max(2, s // 42),
    )

    # Pine Emerald anodized focus ring
    ring_r = int(s * 0.235)
    draw.ellipse(
        [cx - ring_r, cy - ring_r, cx + ring_r, cy + ring_r],
        fill=(11, 12, 14, 255),        # #0B0C0E
        outline=(36, 180, 116, 255),   # #24B474 Pine Emerald
        width=max(2, s // 48),
    )

    # Deep optical glass core
    core_r = int(s * 0.165)
    draw.ellipse(
        [cx - core_r, cy - core_r, cx + core_r, cy + core_r],
        fill=(13, 18, 24, 255),
        outline=(37, 42, 50, 255),
        width=max(1, s // 72),
    )

    # Soft Mint optical coating arc (top-left reflection)
    glint_r = int(s * 0.135)
    draw.arc(
        [cx - glint_r, cy - glint_r, cx + glint_r, cy + glint_r],
        start=205,
        end=295,
        fill=(124, 220, 176, 235),    # #7CDCB0 Soft Mint
        width=max(2, s // 34),
    )

    # Secondary Pine Emerald reflection arc (bottom-right)
    draw.arc(
        [cx - glint_r, cy - glint_r, cx + glint_r, cy + glint_r],
        start=28,
        end=82,
        fill=(36, 180, 116, 145),
        width=max(1, s // 58),
    )

    # Crisp specular highlight dot inside glass
    spec_r = max(2, int(s * 0.036))
    sx, sy = cx - int(s * 0.055), cy - int(s * 0.055)
    draw.ellipse(
        [sx - spec_r, sy - spec_r, sx + spec_r, sy + spec_r],
        fill=(243, 242, 238, 235),     # #F3F2EE Ivory Ink
    )

    # Top-right live emerald tally indicator with dark bezel cutout
    dot_r = max(3, int(s * 0.068))
    dx, dy = int(s * 0.77), int(s * 0.23)
    draw.ellipse(
        [dx - dot_r, dy - dot_r, dx + dot_r, dy + dot_r],
        fill=(34, 197, 94, 255),       # #22C55E Studio Live
        outline=(20, 22, 26, 255),     # #14161A housing halo
        width=max(2, s // 42),
    )
    return img.resize((size, size), Image.Resampling.LANCZOS)


def generate_assets(out_dir: str) -> tuple[str, str]:
    os.makedirs(out_dir, exist_ok=True)
    ico_path = os.path.join(out_dir, "app.ico")
    logo_path = os.path.join(out_dir, "logo.png")

    base = _draw_logo(256)
    base.save(logo_path, format="PNG")
    ico_sizes = [256, 128, 64, 48, 32, 16]
    icons = [_draw_logo(sz) for sz in ico_sizes]
    icons[0].save(ico_path, format="ICO", append_images=icons[1:])
    return ico_path, logo_path


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    ico, png = generate_assets(here)
    print(f"Generated: {ico}, {png}")
