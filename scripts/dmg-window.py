import plistlib
import struct
import sys

WIDTH, HEIGHT, ICON = 560, 340, 112
PLACES = {"Applications": (410, 150), "Bridge.app": (150, 150)}


def blob(data):
    return b"blob" + struct.pack(">I", len(data)) + data


def record(name, what, value):
    return struct.pack(">I", len(name)) + name.encode("utf-16-be") + what + value


def records():
    window = {
        "ShowSidebar": False,
        "ShowStatusBar": False,
        "ShowTabView": False,
        "ShowToolbar": False,
        "ShowPathbar": False,
        "WindowBounds": "{{240, 240}, {%d, %d}}" % (WIDTH, HEIGHT),
    }
    icons = {
        "viewOptionsVersion": 1,
        "arrangeBy": "none",
        "backgroundType": 0,
        "backgroundColorRed": 1.0,
        "backgroundColorGreen": 1.0,
        "backgroundColorBlue": 1.0,
        "gridOffsetX": 0.0,
        "gridOffsetY": 0.0,
        "gridSpacing": 100.0,
        "iconSize": float(ICON),
        "labelOnBottom": True,
        "showIconPreview": False,
        "showItemInfo": False,
        "textSize": 13.0,
    }
    binary = lambda value: blob(plistlib.dumps(value, fmt=plistlib.FMT_BINARY))
    yield record(".", b"bwsp", binary(window))
    yield record(".", b"icvp", binary(icons))
    yield record(".", b"vSrn", b"long" + struct.pack(">I", 1))
    for name in sorted(PLACES, key=str.lower):
        x, y = PLACES[name]
        yield record(name, b"Iloc", blob(struct.pack(">IIII", x, y, 0xFFFFFFFF, 0xFFFF0000)))


def store():
    kept = list(records())
    leaf = struct.pack(">II", 0, len(kept)) + b"".join(kept)
    if len(leaf) > 4096:
        raise SystemExit("dmg-window: a janela não cabe numa folha só")
    tree = struct.pack(">IIIII", 2, 0, len(kept), 1, 4096)
    blocks = [2048 | 11, 32 | 5, 4096 | 12]
    book = struct.pack(">II", len(blocks), 0)
    book += struct.pack(">256I", *(blocks + [0] * (256 - len(blocks))))
    book += struct.pack(">I", 1) + b"\x04DSDB" + struct.pack(">I", 1)
    free = {power: [1 << power] for power in [*range(6, 11), *range(13, 31)]}
    for power in range(32):
        spots = free.get(power, [])
        book += struct.pack(">%dI" % (len(spots) + 1), len(spots), *spots)
    head = struct.pack(">I4sIII", 1, b"Bud1", 2048, 2048, 2048) + b"\x00" * 16
    body = bytearray(4 + 8192)
    for at, data in ((0, head), (4 + 32, tree), (4 + 2048, book), (4 + 4096, leaf)):
        body[at : at + len(data)] = data
    return bytes(body)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("dmg-window: uso: dmg-window.py ARQUIVO")
    with open(sys.argv[1], "wb") as file:
        file.write(store())
