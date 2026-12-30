"""Shared dimensions, in mm. X right, Y back (0 = front edge), Z up."""

import math

U = 19.05
OX = -175.34  # x of the left arrow key's centre
SLOPE = 0.1446
TILT = math.atan(SLOPE)
PLATE_Y, PLATE_Z = 17.9, 53.3  # a point on the top plate
SEAM_Z = 28.0
ROW_Y = 110.6  # y of the number row's centre
CAP_Y = (-3.7, 8.0)  # front and back edge of a key's top, from its centre
CAP_Z = ((13.1, 12.8), (11.7, 10.4), (11.5, 9.2), (12.8, 9.2), (7.6, 9.3))  # their heights, by row
TRAVEL = 4.0

BADGE = (-179.4, -67.0, 173.9, 5.0)  # x0, x1, centre y, half height
PILL = (137.5, 165.6, 173.9, 5.0)
LED_X = 159.2
GROOVES = [182.4 - 4.05 * i for i in range(6)]
VENTS = ((72.5, 125.5), (14.5, 68.0))
PANEL = (83.8, 186.4, 8.4, 31.5)  # y0, y1, z0, z1 of the right hand port recess
JOY = (99.0, 129.0)
PORT_Z = 18.0
SWITCH_Y, DIN_Y = 151.0, 170.5
REAR_DIN = (1.0, -29.6)
REAR_DIN_Z = 21.6
RF = (36.8, 23.0)
CART = (84.5, 160.0, 4.2, 28.0)  # x0, x1, z0, z1
CASS = (-100.0, -50.0, 5.0, 19.2)
USER = (-189.0, -111.0, 5.0, 19.2)
RFSW = (57.3, 67.2, 18.8, 28.0)
FEET = ((169, 178), (-170, 178), (171, 34), (-172, 34))
SCREWS = ((186, 10), (0, 10), (-188, 10))
LABEL = (-24.0, 24.5, 85.0, 124.0)
OUTLINE = (196.7, 17.9, 128.6, 5.0)  # half width, y0, y1, corner radius

# name, centre in key units, width in key units, top legend, front legend
_g = lambda a, b: ("gfx", chr(0xE000 + a), chr(0xE000 + b))
_R1 = [("LEFTARROW", ("one", "\u2190"), None)]
for d, s, c in zip("1234567890", "!\"#$%&'() ", "BLK WHT RED CYN PUR GRN BLU YEL RVS|ON RVS|OFF".split()):
    top = ("one", "0") if d == "0" else ("num", s, d)
    _R1.append((d, top, ("txt", *c.split("|"))))
_R1 += [
    ("PLUS", ("one", "+"), _g(0x166, 0x15B)),
    ("MINUS", ("one", "-"), _g(0x15C, 0x15D)),
    ("POUND", ("one", "\u00a3"), _g(0x168, 0x169)),
    ("CLR_HOME", ("two", "CLR", "HOME"), None),
    ("INST_DEL", ("two", "INST", "DEL"), None),
]
_C = dict(zip("QWERTYUIOPASDFGHJKLZXCVBNM",
    (0x16B, 0x173, 0x171, 0x172, 0x163, 0x177, 0x178, 0x162, 0x179, 0x16F,
     0x170, 0x16E, 0x16C, 0x17B, 0x165, 0x174, 0x175, 0x161, 0x176,
     0x16D, 0x17D, 0x17C, 0x17E, 0x17F, 0x16A, 0x167)))
_let = lambda s: [(c, ("one", c), _g(_C[c], 0x141 + ord(c) - 65)) for c in s]

KEYS = []  # name, row, u, width, top, front


def _row(row, u, keys):
    for k in keys:
        name, top, front = k[:3]
        w = k[3] if len(k) > 3 else 1
        KEYS.append((name, row, u + w / 2, w, top, front))
        u += w


_row(0, -0.5, _R1)
_row(1, -0.5, [("CTRL", ("wide", "CTRL", 1.0), None, 1.5)] + _let("QWERTYUIOP") + [
    ("AT", ("one", "@"), _g(0x164, 0x17A)),
    ("ASTERISK", ("one", "*"), _g(0x17F - 0x20, 0x140)),
    ("UPARROW", ("one", "\u2191"), ("pi",)),
    ("RESTORE", ("wide", "RESTORE", 0.12), None, 1.5)])
_row(2, -0.75, [("RUN_STOP", ("two", "RUN", "STOP"), None),
    ("SHIFT_LOCK", ("two", "SHIFT", "LOCK"), None)] + _let("ASDFGHJKL") + [
    ("COLON", ("pun", "[", ":"), None), ("SEMICOLON", ("pun", "]", ";"), None),
    ("EQUALS", ("one", "="), None), ("RETURN", ("wide", "RETURN", 0.35), None, 2)])
_row(3, -0.75, [("COMMODORE", ("cbm",), None),
    ("LSHIFT", ("wide", "SHIFT", 1.0), None, 1.5)] + _let("ZXCVBNM") + [
    ("COMMA", ("pun", "<", ","), None), ("PERIOD", ("pun", ">", "."), None),
    ("SLASH", ("pun", "?", "/"), None), ("RSHIFT", ("wide", "SHIFT", 1.0), None, 1.5),
    ("CRSR_UD", ("crsr", "v"), None), ("CRSR_LR", ("crsr", "h"), None)])
_row(4, 2.0, [("SPACE", None, None, 9)])
FU = 17.39
for i in range(4):
    n = 2 * i + 1
    KEYS.append((f"F{n}", i, FU, 1.5, ("fn", str(n)), ("fn", str(n + 1))))
assert len(KEYS) == 66 and len({k[0] for k in KEYS}) == 66


def key_xy(row, u):
    """Key centre in the Keyboard frame (x, distance up the slope)."""
    return OX + u * U, (ROW_Y - PLATE_Y) / math.cos(TILT) - row * U


def plate_z(y):
    return PLATE_Z + SLOPE * (y - PLATE_Y)
