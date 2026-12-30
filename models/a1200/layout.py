"""Shared dimensions, in mm, in the deck's frame: X right (0 = middle), Y up the
slope of the deck (0 = rear edge of the number row), Z off the deck. The case is
drafted along Z, so everything is built here and tilted to stand on the table."""

import math

U = 19.05
OX = -223.3  # x of the left edge of the keys
KX, KY = 0.5, 0.2  # the keys' place in their openings
SLOPE = 0.3039
FLOOR = -45.32  # the bottom of the case is z = FLOOR - SLOPE * y
TABLE, TABLE_SLOPE = -50.27, 0.2943  # the table under it, likewise
TILT = math.atan(TABLE_SLOPE)
NOSE = -124.5

SLAT = -8.35  # the lower level behind the deck
STEP = 57.6
SEAM_F, SEAM_R = -7.4, -41.7  # between the halves: at the deck, at the housing
LIP_F, LIP_R = -15.0, -46.6
GROOVES = [106.4 - 5.97 * i for i in range(7)]
GROOVE_X = 229.2
WELL_C = (0.93, 0.62)
WELL_Z = -11.6
TRAVEL = 4.0

BADGE = (-224.6, -175.0, 37.6, 50.3)
LED_X = (418.6 + OX + .1, 434.75 + OX)
LEDS = (("HardDisk", 25.75, 28.0), ("Floppy", 17.8, 20.05), ("Power", 9.8, 12.05))
LED_NAMES = (("H. DISK", 27.0), ("F. DISK", 19.0), ("POWER", 11.0))

# Floppy side
SLANT = ((10.2, SLAT), (14.8, -26.9))  # rear edge of the front post
THUMB = (62.2, -14.8, 20.5)  # y, z, radius of the scoop
SLOT = (14.6, 109.0)
BUTTON = (89.3, 106.8, -38.7, -31.2)
CREASE = 87.5

# Rear, x (seen from the front) and z. The wall is at y = REAR
REAR = 97.5
PORTS = (  # name, x0, x1, screws' distance, half width of the shell, pins
    ("DB9M", 132.8, 166.3, 25.0, 8.5, (5, 4)), ("DB9M", 96.6, 130.0, 25.0, 8.5, (5, 4)),
    ("DB23F", 42.4, 92.7, 44.4, 17.0, (12, 11)), ("DB25M", -14.8, 37.9, 47.0, 19.6, (13, 12)),
    ("DB25F", -72.6, -19.2, 47.0, 19.6, (13, 12)), ("DB23M", -154.0, -101.8, 44.4, 18.2, (12, 11)))
PORT_Z = (-69.3, -55.7)
AUDIO, AUDIO_X = (-100.0, -74.4), (-80.8, -93.7)
COMP, COMP_X = (-168.2, -155.2), -161.8
RF, RF_X = (-200.4, -174.3), -193.5
RCA_Z = -62.0
POWER = (-222.6, -204.6, -66.4, -52.0)
BLANK = (166.9, 226.0, -71.8, -54.2)
REAR_TEXT = (("1  MOUSE", 149.5, -53.0), ("2  JOYSTICK", 113.3, -53.0), ("DISK DRIVE", 67.5, -53.0), ("SERIAL PORT", 11.5, -53.0),
             ("PARALLEL PORT", -46, -53.0), ("R  AUDIO  L", -87.2, -53.0), ("VIDEO", -128, -53.0), ("COMP.", -161.8, -53.0),
             ("R.F. MODULATOR", -187.3, -53.0), ("POWER", -213.6, -68.7))

# Underneath, x and y
FEET = ((206.5, 80.6), (212.3, -85.0), (-206.5, 80.6), (-212.3, -85.0))
TRAPDOOR = (28.6, 198.4, -90.7, -9.0)
SCREWS = ((210.2, -111.5), (-0.8, -111.5), (-210, -111.5))
EAR_SCREWS = ((236.4, 3.4), (-236, 3.4))
HOLES = ((193.0, 71.8), (-223.3, -76.7))
VENTS = [17.2, 22.4, 27.5, 32.7, 41, 46.1, 66.5, 71.5, 82, 87, 92, 97.2, 102.3, 112.6, 117.4, 138.2, 143.3] + [151.2 + 5.08 * i for i in range(9)]
VENTS = VENTS + [-x for x in VENTS] + [-196.9]
CLIPS = (56.3, 128.1, -56.3, -128.1)
LABEL = (-24.0, 26.3, 12.1, 50.6)  # in -x and y, as it is read
STICKER = (-19.2, 25.4, 51.4, 64.0)


def floor(y):
    return FLOOR - SLOPE * y


def table(y):
    return TABLE - TABLE_SLOPE * y


# Heights of a key's top over the deck, at its front and rear edge
CAP_Y = (-6.4, 7.8)
CAP_Z = {-1: (7.2, 5.6), 0: (7.8, 6.2), 1: (7.35, 4.8), 2: (7.7, 4.0), 3: (8.9, 5.0), 4: (10.0, 5.6)}

# name, row, left edge and width in key units, dark, legend, front legend
KEYS = []


def _row(row, u, keys):
    for k in keys:
        if isinstance(k, (int, float)):
            u += k
            continue
        name, legend, *r = k
        w = r[0] if r else 1
        KEYS.append((name, row, u, w, r[1] if len(r) > 1 else False, legend, r[2] if len(r) > 2 else None))
        u += w


_let = lambda s: [(c, ("big", c)) for c in s]
_row(-1, 0, [("ESC", ("word", "Esc"), 1, True), .5] + [(f"F{i}", ("word", f"F{i}"), 1.25, True) for i in range(1, 6)] + [.5]
     + [(f"F{i}", ("word", f"F{i}"), 1.25, True) for i in range(6, 11)])
_row(0, 0, [("BACKQUOTE", ("num", "~", "`"), 1.5, True)] + [(d, ("num", s, d)) for d, s in zip("1234567890", "!\"\u00a3$%^&*()")]
     + [("MINUS", ("num", "_", "-")), ("EQUALS", ("num", "+", "=")), ("BACKSLASH", ("num", "|", "\\")), ("BACKSPACE", ("arrow", "l"), 1, True),
        .5, ("DEL", ("word", "Del"), 1.5, True), ("HELP", ("word", "Help"), 1.5, True), .5]
     + [(n, ("sign", c), 1, True, f) for n, c, f in (("KP_LPAREN", "(", "Num L"), ("KP_RPAREN", ")", "Scr L"), ("KP_DIVIDE", "/", "Sys Rq"), ("KP_MULTIPLY", "*", "Prt Sc"))])
_pad = lambda ds, fs: [(f"KP_{d}", ("big", d), 1, False, f) for d, f in zip(ds, fs)]
_row(1, 0, [("TAB", ("tab",), 2, True)] + _let("QWERTYUIOP") + [("LBRACKET", ("num", "{", "[")), ("RBRACKET", ("num", "}", "]")),
     .0, ("RETURN", ("return",), 1.5, True), 4] + _pad("789", ("Home", "up", "Pg Up")) + [("KP_MINUS", ("sign", "-"), 1, True)])
_row(2, 0, [("CTRL", ("word", "Ctrl"), 1.25, True), ("CAPS_LOCK", ("caps",), 1, True)] + _let("ASDFGHJKL")
     + [("SEMICOLON", ("num", ":", ";")), ("QUOTE", ("num", "@", "#")), ("INTL_HASH", None), 2.75, ("UP", ("arrow", "u")), 1.5]
     + _pad("456", ("left", None, "right")) + [("KP_PLUS", ("sign", "+"), 1, True)])
_row(3, 0, [("LSHIFT", ("shift",), 1.75, True), ("INTL_LEFT", None)] + _let("ZXCVBNM") + [("COMMA", ("num", "<", ",")), ("PERIOD", ("num", ">", ".")),
     ("SLASH", ("num", "?", "/")), ("RSHIFT", ("shift",), 2.75, True), .5, ("LEFT", ("arrow", "l")), ("DOWN", ("arrow", "d")), ("RIGHT", ("arrow", "r")), .5]
     + _pad("123", ("End", "down", "Pg Dn")) + [("KP_ENTER", ("enter",), 1, True)])
_row(4, .75, [("LALT", ("word", "Alt"), 1.25, True), ("LAMIGA", ("amiga", True), 1.25, True), ("SPACE", None, 9), ("RAMIGA", ("amiga", False), 1.25, True),
     ("RALT", ("word", "Alt"), 1.25, True), 4.75, ("KP_0", ("big", "0"), 2, False, "Ins"), ("KP_PERIOD", ("dot",), 1, False, "Del")])
assert len(KEYS) == 96 and len({k[0] for k in KEYS}) == 96


def key_xy(row, u, w):
    """A key's centre. RETURN and KP_ENTER are two rows high: their upper one's."""
    return OX + (u + w / 2) * U + KX, (U if row < 0 else -(row + .5) * U) + KY
