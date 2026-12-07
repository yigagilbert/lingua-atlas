#!/usr/bin/env python3
"""Render the README globe animation from the atlas's own data.

Every dot is a Glottolog language at its published coordinates (Glottolog has
coordinates for most, not all, of the atlas's languages). Languages of Uganda, Kenya
and Tanzania are coloured by their ASR status from `atlas gaps` (threshold 100). Writes
PNG frames, then an animated WebP and a still poster (for reduced motion) with
img2webp/cwebp.

    python3 scripts/render_globe.py --glottolog ../glottolog-cldf/cldf \
        --font-dir path/to/inter --out docs/assets

Needs Pillow and numpy, the built `atlas` binary, the Inter font family (OFL) and
img2webp (libwebp). Output is deterministic for the same inputs.
"""

import argparse
import csv
import json
import math
import shutil
import subprocess
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[1]

# Brand palette (the dark logo variant).
BG_EDGE = (8, 13, 24)
BG_CENTER = (17, 24, 39)
INK = (243, 244, 246)
MUTED = (154, 165, 177)
FAINT = (82, 96, 109)
TEAL = (94, 234, 212)
AMBER = (251, 191, 36)
ROSE = (251, 113, 133)
WORLD = (148, 163, 184)

GROUPS = {
    "COVERED": ("covered", TEAL),
    "INCOMPLETE": ("incomplete", AMBER),
}
GAP = ("gap", ROSE)  # NON_COMMERCIAL_ONLY, MULTILINGUAL_ONLY, DATA_ONLY, NOTHING

W, H = 1280, 640           # output size
SS = 2                     # supersampling factor
CX, CY, R = 890, 330, 288  # globe centre and radius (output pixels)
TILT = math.radians(8)     # view latitude: look slightly from the north
OUT_W, OUT_H = 1120, 560  # encoded size
FPS = 20
SECONDS = 10
SWAY = math.radians(30)   # the globe sways this far either side of East Africa


def load_languages(glottolog):
    out = []
    with open(Path(glottolog) / "languages.csv", newline="") as f:
        for row in csv.DictReader(f):
            if row["Level"] == "language" and row["Latitude"] and row["Longitude"]:
                out.append((row["Glottocode"], float(row["Latitude"]), float(row["Longitude"])))
    return out


def store_language_count():
    """The atlas's own language count (`atlas stats`), which the README also uses."""
    rows = json.loads(subprocess.check_output(
        [str(ROOT / "target/release/atlas"), "--json", "stats"], cwd=ROOT, text=True))
    return int(rows[0]["languages"])


def load_statuses():
    statuses = {}
    for country in ("UG", "KE", "TZ"):
        rows = json.loads(subprocess.check_output(
            [str(ROOT / "target/release/atlas"), "--json", "gaps", "--country", country,
             "--task", "asr"], cwd=ROOT, text=True))
        for row in rows:
            statuses[row["glottocode"]] = row["status"]
    return statuses


def project(lat, lon, lon0, lat0=TILT):
    """Orthographic projection; returns x, y (up), z (towards the viewer)."""
    phi, lam = np.radians(lat), np.radians(lon) - lon0
    x = np.cos(phi) * np.sin(lam)
    y = np.cos(lat0) * np.sin(phi) - np.sin(lat0) * np.cos(phi) * np.cos(lam)
    z = np.sin(lat0) * np.sin(phi) + np.cos(lat0) * np.cos(phi) * np.cos(lam)
    return x, y, z


def radial_gradient(size, center, radius, inner, outer):
    w, h = size
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    d = np.clip(np.hypot(xx - center[0], yy - center[1]) / radius, 0, 1)[..., None]
    d = d ** 1.6
    img = np.array(inner, np.float32) * (1 - d) + np.array(outer, np.float32) * d
    return Image.fromarray(img.astype(np.uint8), "RGB")


def font(font_dir, weight, size):
    names = {"regular": "400Regular/Inter_400Regular.ttf",
             "medium": "500Medium/Inter_500Medium.ttf",
             "semibold": "600SemiBold/Inter_600SemiBold.ttf"}
    return ImageFont.truetype(str(Path(font_dir) / names[weight]), size * SS)


def static_layers(font_dir, world_count):
    s = SS
    w, h, cx, cy, r = W * s, H * s, CX * s, CY * s, R * s
    base = radial_gradient((w, h), (cx, cy), w * 0.75, BG_CENTER, BG_EDGE).convert("RGBA")

    # Atmosphere: a soft teal halo just outside the limb.
    halo = Image.new("L", (w, h), 0)
    ImageDraw.Draw(halo).ellipse([cx - r * 1.04, cy - r * 1.04, cx + r * 1.04, cy + r * 1.04],
                                 fill=70)
    halo = halo.filter(ImageFilter.GaussianBlur(26 * s))
    inner = Image.new("L", (w, h), 0)
    ImageDraw.Draw(inner).ellipse([cx - r, cy - r, cx + r, cy + r], fill=255)
    halo = Image.fromarray(np.minimum(np.array(halo), 255 - np.array(inner)).astype(np.uint8))
    base.paste(Image.new("RGBA", (w, h), TEAL + (255,)), (0, 0), halo)

    # Sphere body: lit from the upper left, semi-transparent so the far side shows faintly.
    yy, xx = np.mgrid[0:h, 0:w].astype(np.float32)
    nx, ny = (xx - cx) / r, (yy - cy) / r
    inside = nx ** 2 + ny ** 2 <= 1
    nz = np.sqrt(np.clip(1 - nx ** 2 - ny ** 2, 0, 1))
    light = np.clip(-0.45 * nx - 0.55 * ny + 0.70 * nz, 0, 1)
    shade = (np.array((12, 20, 36), np.float32) * (1 - light[..., None])
             + np.array((24, 40, 62), np.float32) * light[..., None])
    alpha = np.where(inside, 205, 0).astype(np.uint8)
    body = Image.fromarray(np.dstack([shade.astype(np.uint8), alpha]), "RGBA")
    # Rim light: a thin bright edge, strongest towards the light.
    rim = np.clip((np.hypot(nx, ny) - 0.965) / 0.035, 0, 1) * inside
    rim_alpha = (rim * (60 + 80 * np.clip(-nx - ny, 0, 1))).astype(np.uint8)
    rim_img = Image.fromarray(np.dstack([np.full((h, w), c, np.uint8) for c in TEAL]
                                        + [rim_alpha]), "RGBA")
    body = Image.alpha_composite(body, rim_img)

    # Text block.
    text = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    d = ImageDraw.Draw(text)
    x0 = 84 * s
    d.text((x0, 150 * s), "EVERY DOT IS A LANGUAGE", font=font(font_dir, "semibold", 15),
           fill=TEAL, spacing=0)
    title = font(font_dir, "semibold", 40)
    d.text((x0, 182 * s), "Which languages does", font=title, fill=INK)
    d.text((x0, 232 * s), "AI actually serve?", font=title, fill=INK)
    body_font = font(font_dir, "regular", 17)
    d.text((x0, 300 * s), f"{world_count:,} languages from Glottolog, linked to the", font=body_font,
           fill=MUTED)
    d.text((x0, 325 * s), "models and datasets published for them.", font=body_font,
           fill=MUTED)
    label = font(font_dir, "medium", 13)
    d.text((x0, 392 * s), "SPEECH RECOGNITION IN UGANDA, KENYA AND TANZANIA",
           font=label, fill=FAINT)
    legend = [(TEAL, "Covered by a commercially usable model"),
              (AMBER, "Model exists, licence chain incomplete"),
              (ROSE, "No targeted, commercially usable model")]
    item = font(font_dir, "regular", 16)
    for i, (color, words) in enumerate(legend):
        y = (424 + i * 32) * s
        d.ellipse([x0, y + 3 * s, x0 + 12 * s, y + 15 * s], fill=color)
        d.text((x0 + 24 * s, y), words, font=item, fill=INK)
    d.text((x0, 548 * s), "Glottolog 5.4 · Hugging Face · atlas gaps, threshold 100",
           font=font(font_dir, "regular", 13), fill=FAINT)
    return base, body, text


def rounded_mask(radius=28):
    mask = Image.new("L", (W, H), 0)
    ImageDraw.Draw(mask).rounded_rectangle([0, 0, W - 1, H - 1], radius=radius, fill=255)
    return mask


def ease(t):
    return t * t * (3 - 2 * t)


def render(languages, statuses, font_dir, frames_dir, frames, start=0, count=0):
    s = SS
    cx, cy, r = CX * s, CY * s, R * s
    base, body, text = static_layers(font_dir, store_language_count())
    mask = rounded_mask()
    lat = np.array([l[1] for l in languages])
    lon = np.array([l[2] for l in languages])
    group = []
    for code, _, _ in languages:
        status = statuses.get(code)
        group.append(None if status is None else GROUPS.get(status, GAP))
    focus = np.array([g is not None for g in group])
    # Draw order: gaps, then incomplete, then covered on top.
    rank = {None: 0, "gap": 1, "incomplete": 2, "covered": 3}
    order = np.argsort([rank[g[0] if g else None] for g in group], kind="stable")
    ea_lat, ea_lon = -1.5, 34.5  # centre of the three countries, for the callout

    meridians = np.arange(-180, 180, 30)
    parallels = np.arange(-60, 61, 30)
    for f in range(start, min(frames, start + count) if count else frames):
        t = f / frames
        # A slow sinusoidal sway centred on East Africa; seamless at the loop point.
        lon0 = math.radians(ea_lon) + SWAY * math.sin(2 * math.pi * t)
        frame = base.copy()
        x, y, z = project(lat, lon, lon0)
        px, py = cx + r * x, cy - r * y

        back = ImageDraw.Draw(frame, "RGBA")
        for i in np.where(z <= 0)[0]:
            a = int(26 * (1 + z[i]))
            rad = 1.1 * s
            back.ellipse([px[i] - rad, py[i] - rad, px[i] + rad, py[i] + rad],
                         fill=WORLD + (a,))
        frame = Image.alpha_composite(frame, body)
        d = ImageDraw.Draw(frame, "RGBA")

        # Graticule: parallels are fixed under this rotation; meridians move.
        for p in parallels:
            pts = [project(p, lo, lon0) for lo in range(-180, 181, 3)]
            seg = [(cx + r * a, cy - r * b) for a, b, c in pts if c > 0]
            if len(seg) > 1:
                d.line(seg, fill=(148, 163, 184, 13), width=s)
        for m in meridians:
            pts = [project(la, m, lon0) for la in range(-90, 91, 3)]
            seg = []
            for a, b, c in pts:
                if c > 0:
                    seg.append((cx + r * a, cy - r * b))
                elif len(seg) > 1:
                    d.line(seg, fill=(148, 163, 184, 13), width=s)
                    seg = []
                else:
                    seg = []
            if len(seg) > 1:
                d.line(seg, fill=(148, 163, 184, 13), width=s)

        # Front hemisphere: world languages, limb-darkened.
        front = np.where((z > 0) & ~focus)[0]
        for i in front:
            zi = z[i]
            a = int(40 + 150 * zi ** 0.7)
            rad = (0.9 + 0.6 * zi) * s
            d.ellipse([px[i] - rad, py[i] - rad, px[i] + rad, py[i] + rad], fill=WORLD + (a,))

        # East African languages, coloured by status, with a glow and a pulse on covered.
        glow = Image.new("RGBA", frame.size, (0, 0, 0, 0))
        g = ImageDraw.Draw(glow, "RGBA")
        for i in order:
            if not focus[i] or z[i] <= 0:
                continue
            name, color = group[i]
            zi = z[i]
            vis = min(1.0, zi / 0.25)
            rad = (1.6 + 1.1 * zi) * s
            g.ellipse([px[i] - rad * 3, py[i] - rad * 3, px[i] + rad * 3, py[i] + rad * 3],
                      fill=color + (int(70 * vis),))
            d.ellipse([px[i] - rad, py[i] - rad, px[i] + rad, py[i] + rad],
                      fill=color + (int(255 * vis),))
            if name == "covered":
                phase = (t * 6 + (i % 7) / 7) % 1
                pr = rad + phase * 9 * s
                d.ellipse([px[i] - pr, py[i] - pr, px[i] + pr, py[i] + pr],
                          outline=color + (int(170 * (1 - phase) * vis),), width=s)
        glow = glow.filter(ImageFilter.GaussianBlur(5 * s))
        frame = Image.alpha_composite(frame, glow)
        d = ImageDraw.Draw(frame, "RGBA")
        # Redraw focus dots crisply over their glow.
        for i in order:
            if not focus[i] or z[i] <= 0:
                continue
            _, color = group[i]
            zi = z[i]
            vis = min(1.0, zi / 0.25)
            rad = (1.6 + 1.1 * zi) * s
            d.ellipse([px[i] - rad, py[i] - rad, px[i] + rad, py[i] + rad],
                      fill=color + (int(255 * vis),))

        # Callout, fading in while the region faces the viewer.
        ex, ey, ez = project(ea_lat, ea_lon, lon0)
        vis = ease(float(np.clip((ez - 0.4) / 0.3, 0, 1)))
        if vis > 0:
            ax, ay = cx + r * ex, cy - r * ey
            f1 = font(font_dir, "semibold", 14)
            f2 = font(font_dir, "regular", 12)
            title = "Uganda · Kenya · Tanzania"
            sub = f"{int(focus.sum())} languages, coloured by ASR status"
            tw = max(f1.getlength(title), f2.getlength(sub))
            pad = 14 * s
            bx, by = ax + 80 * s, ay - 175 * s
            bx = min(bx, W * s - 40 * s - tw - 2 * pad - 20 * s)
            col = INK + (int(170 * vis),)
            d.ellipse([ax - 46 * s, ay - 46 * s, ax + 46 * s, ay + 46 * s],
                      outline=(243, 244, 246, int(90 * vis)), width=s)
            sx, sy = ax + 46 * s * 0.62, ay - 46 * s * 0.78
            d.line([(sx, sy), (bx, by), (bx + 20 * s, by)], fill=col, width=s)
            # Label panel: dark glass with a hairline teal edge.
            px0, py0 = bx + 20 * s, by - 26 * s
            px1, py1 = px0 + tw + 2 * pad, by + 26 * s
            d.rounded_rectangle([px0, py0, px1, py1], radius=10 * s,
                                fill=(10, 16, 30, int(225 * vis)),
                                outline=TEAL + (int(70 * vis),), width=s)
            d.text((px0 + pad, by - 19 * s), title, font=f1, fill=INK + (int(255 * vis),))
            d.text((px0 + pad, by + 2 * s), sub, font=f2, fill=MUTED + (int(255 * vis),))

        frame = Image.alpha_composite(frame, text)
        out = frame.resize((W, H), Image.LANCZOS)
        out.putalpha(mask)
        out = out.resize((OUT_W, OUT_H), Image.LANCZOS)
        out.save(frames_dir / f"f{f:04d}.png")
        if f % 30 == 0:
            print(f"frame {f}/{frames}", flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__,
                                     formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--glottolog", default="../glottolog-cldf/cldf")
    parser.add_argument("--font-dir", required=True,
                        help="directory holding Inter's 400Regular/, 500Medium/, 600SemiBold/")
    parser.add_argument("--out", default="docs/assets")
    parser.add_argument("--frames", type=int, default=FPS * SECONDS)
    parser.add_argument("--quality", type=int, default=64)
    parser.add_argument("--keep-frames", metavar="DIR")
    parser.add_argument("--window", type=int, nargs=2, default=(0, 0), metavar=("START", "COUNT"),
                        help="render only COUNT frames from START (for previews)")
    args = parser.parse_args()

    languages = load_languages(args.glottolog)
    statuses = load_statuses()
    out = Path(args.out)
    out.mkdir(parents=True, exist_ok=True)
    frames_dir = Path(args.keep_frames or tempfile.mkdtemp(prefix="globe-"))
    frames_dir.mkdir(parents=True, exist_ok=True)
    render(languages, statuses, args.font_dir, frames_dir, args.frames, *args.window)
    frames = sorted(frames_dir.glob("f*.png"))
    delay = round(1000 / FPS)
    subprocess.run(["img2webp", "-loop", "0", "-lossy", "-q", str(args.quality), "-m", "6",
                    "-d", str(delay), *map(str, frames), "-o", str(out / "globe.webp")],
                   check=True, capture_output=True)
    poster = frames[0]
    subprocess.run(["cwebp", "-q", "90", str(poster), "-o", str(out / "globe-still.webp")],
                   check=True, capture_output=True)
    if not args.keep_frames:
        shutil.rmtree(frames_dir)
    for name in ("globe.webp", "globe-still.webp"):
        print(name, (out / name).stat().st_size, "bytes")


if __name__ == "__main__":
    main()
