import io
import re
import sys
from pathlib import Path

from PIL import Image, ImageCms, ImageDraw, ImageFont, ImageStat

SECTIONS = ["agents", "bridge", "presets", "history", "settings"]
THEMES = ["light", "dark"]
GLASSES = {"mica": "Mica", "acrylic": "Acrylic"}
GLASS_SECTIONS = ["agents", "settings"]
THEMED = [
    ("agents", "dark", "nocturne-rose"),
    ("agents", "light", "sunlit-parchment"),
    ("settings", "dark", "nocturne-rose"),
    ("agents", "dark", "cathode-amber"),
    ("agents", "dark", "ember-hollow"),
    ("agents", "light", "silver-point-light"),
]
FIRST_OPEN = [
    ("first-login", "light", "o login"),
    ("first-login", "dark", "o login"),
    ("first-pairing", "dark", "o parear"),
    ("first-agent", "light", "o primeiro agente"),
    ("first-welcome", "dark", "as boas-vindas"),
]
HEIGHT = 800
GAP = 24
HEADER = 56
BACKGROUND = (219, 219, 219)
INK = (26, 26, 26)
FONTS = [
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
]


def fail(text):
    print(f"side-by-side: {text}", file=sys.stderr)
    sys.exit(2)


def load(path):
    try:
        with Image.open(path) as image:
            profile = image.info.get("icc_profile")
            pixels = image.convert("RGB")
    except (OSError, SyntaxError):
        return None
    if profile:
        source = ImageCms.ImageCmsProfile(io.BytesIO(profile))
        pixels = ImageCms.profileToProfile(pixels, source, ImageCms.createProfile("sRGB"))
    return pixels


def look(image):
    seen = ImageStat.Stat(image.convert("L").resize((32, 32), Image.Resampling.BOX))
    return seen.mean[0] / 255, seen.stddev[0] / 255


def pair(mac, windows, title, glass, font, older):
    sides = [side.resize((side.width * HEIGHT // side.height, HEIGHT), Image.Resampling.LANCZOS) for side in (mac, windows)]
    left, right = (side.width for side in sides)
    joined = Image.new("RGB", (left + right + GAP * 3, HEIGHT + HEADER + GAP), BACKGROUND)
    joined.paste(sides[0], (GAP, HEADER))
    joined.paste(sides[1], (GAP * 2 + left, HEADER))
    draw = ImageDraw.Draw(joined)
    draw.text((GAP, HEADER - 18), f"Mac{older} · {title}", fill=INK, font=font, anchor="ls")
    suffix = f" · {glass}" if glass else ""
    draw.text((GAP * 2 + left, HEADER - 18), f"Windows · {title}{suffix}", fill=INK, font=font, anchor="ls")
    return joined


def wanted():
    for theme in THEMES:
        word = "escuro" if theme == "dark" else "claro"
        for section in SECTIONS:
            yield section, theme, "", None, f"{section} · {word}"
        yield "appearance", theme, "", None, f"aparência, os temas {word}s"
        for glass in GLASSES:
            for section in GLASS_SECTIONS:
                yield section, theme, "", glass, f"{section} · {word}"
    for section, theme, palette in THEMED:
        yield section, theme, f"-{palette}", None, f"{section} · {palette}"
    for section, theme, title in FIRST_OPEN:
        yield section, theme, "", None, title
    yield "first-welcome", "dark", "-maximo", None, "as boas-vindas, texto no Máximo e janela pequena"


def main():
    if len(sys.argv) not in (5, 6):
        fail("uso: python3 scripts/side-by-side.py <prints do Mac> <prints do Windows> <saída> <sha de 7> [<sha de 7 dos prints do Mac, se for outro>]")
    mac_folder, windows_folder, out = (Path(folder) for folder in sys.argv[1:4])
    sha = sys.argv[4]
    mac_sha = sys.argv[5] if len(sys.argv) == 6 else sha
    for one in (sha, mac_sha):
        if not re.fullmatch("[0-9a-f]{7}", one):
            fail(f"o sha devia ter 7 letras de hexa, e é '{one}'.")
    older = f" ({mac_sha})" if mac_sha != sha else ""
    face = next((font for font in FONTS if Path(font).exists()), None)
    if face is None:
        fail(f"não achei a letra dos títulos: {', '.join(FONTS)}")
    font = ImageFont.truetype(face, 22)
    out.mkdir(parents=True, exist_ok=True)
    problems, looks, made = [], {}, []
    for section, theme, colors, glass, title in wanted():
        infix = f"glass-{glass}-" if glass else ""
        label = f"Windows {glass}" if glass else "Windows"
        name = f"{infix}{section}-{theme}{colors}-{sha}.png"
        images = []
        for side, path in (
            ("Mac", mac_folder / f"bridge-mac-{section}-{theme}{colors}-{mac_sha}.png"),
            (label, windows_folder / f"bridge-windows-{name}"),
        ):
            image = load(path)
            if image is None:
                problems.append(f"falta o print do {side} da aba {section} no {theme}: {path}")
                continue
            mean, spread = look(image)
            if spread < 0.02:
                problems.append(f"o print do {side} da aba {section} no {theme} é de uma cor só (média {mean:.2f}): a tela não foi gravada?")
            looks[side, section, theme + colors] = mean
            images.append(image)
        if len(images) == 2:
            pair(*images, title, GLASSES.get(glass), font, older).save(out / f"pair-{name}")
            made.append(f"pair-{name}")
    for side in ["Mac", "Windows", *(f"Windows {glass}" for glass in GLASSES)]:
        for section in SECTIONS:
            light, dark = (looks.get((side, section, theme)) for theme in THEMES)
            if light is not None and dark is not None and dark > light - 0.05:
                problems.append(f"no {side}, a aba {section} no escuro (média {dark:.2f}) devia ser mais escura que no claro ({light:.2f}): o tema não pegou?")
    print(f"side-by-side: {len(made)} pares em {out}")
    for name in made:
        print(f"  {name}")
    for problem in problems:
        print(f"side-by-side: {problem}", file=sys.stderr)
    sys.exit(1 if problems else 0)


if __name__ == "__main__":
    main()
