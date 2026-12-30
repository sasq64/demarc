"""Shared dimensions, in mm. X right, Y back (0 = front edge), Z up (0 = table)."""
import math

W, DEPTH, H = 470.0, 292.0, 60.0
HW = W / 2
KB_HW = 233.0  # the keyboard part's upper shell; the cheeks and the rear box reach HW
TRAY_HW = 231.0  # the lower shell
BOTTOM_Z = 2.0  # underside of the tray; the feet reach the table

# ---------------------------------------------------------------- outline from the side (y, z)
TILT = math.radians(10.75)  # the deck the key wells are in
Z0 = 25.8  # height of the deck over y = 0
RIDGE_Y = 120.0  # front of the ridge with the function keys, and of the cheeks
LEDGE_Z = 55.0  # the ledge's front edge
GROOVE = (159.2, 162.4)  # between the ridge and the rear box
LEDGE_TILT = math.atan2(H - LEDGE_Z, GROOVE[0] - RIDGE_Y)
GROOVE_Z = 56.5
SEAM = (17.0, 0.2)  # the joint of the shells along the keyboard's sides: z at y = 0 and its slope
PLATE_Z = 10.5  # lower edge of the rear box's side plates and of the cheeks' tails


def deck(y):
    return Z0 + math.tan(TILT) * y


def fillet(poly, radii):
    """The polygon with the corners in radii (index: radius) rounded, in steps of at most 22.5 degrees."""
    out = []
    n = len(poly)
    for i, p in enumerate(poly):
        r = radii.get(i)
        if not r:
            out.append(p)
            continue
        a, b = poly[i - 1], poly[(i + 1) % n]
        ua, ub = (a[0] - p[0], a[1] - p[1]), (b[0] - p[0], b[1] - p[1])
        la, lb = math.hypot(*ua), math.hypot(*ub)
        ua, ub = (ua[0] / la, ua[1] / la), (ub[0] / lb, ub[1] / lb)
        th = math.acos(max(-1, min(1, ua[0] * ub[0] + ua[1] * ub[1])))
        t = min(r / math.tan(th / 2), .48 * la, .48 * lb)
        r = t * math.tan(th / 2)
        m = (ua[0] + ub[0], ua[1] + ub[1])
        lm = math.hypot(*m)
        c = (p[0] + m[0] / lm * r / math.sin(th / 2), p[1] + m[1] / lm * r / math.sin(th / 2))
        a0 = math.atan2(p[1] + ua[1] * t - c[1], p[0] + ua[0] * t - c[0])
        a1 = math.atan2(p[1] + ub[1] * t - c[1], p[0] + ub[0] * t - c[0])
        d = (a1 - a0 + math.pi) % (2 * math.pi) - math.pi
        k = max(2, math.ceil(abs(d) / math.radians(22.5) - 1e-6))
        out += [(c[0] + r * math.cos(a0 + d * j / k), c[1] + r * math.sin(a0 + d * j / k)) for j in range(k + 1)]
    return out


END_R = 2.5  # the rounding where a part's end meets its other faces
# upper shell of the keyboard part: the round nose, deck, and back along the seam
SLAB = fillet([(0.0, SEAM[0]), (0.0, deck(0.0)), (RIDGE_Y + 3, deck(RIDGE_Y + 3)), (RIDGE_Y + 3, SEAM[0] + SEAM[1] * (RIDGE_Y + 3))], {0: 3.0, 1: 4.5})
# lower shell: undercut at the front, its top inside the slab and the boxes
TRAY = fillet([(30.0, BOTTOM_Z), (3.0, 16.6), (3.0, 18.6), (RIDGE_Y + 3, 43.0), (290.5, 43.0), (290.5, BOTTOM_Z)], {0: 5.0})
# ridge and cheeks
CHEEK = fillet([(RIDGE_Y, 33.5), (RIDGE_Y, LEDGE_Z), (GROOVE[0], H), (GROOVE[0], PLATE_Z), (GROOVE[0] - 8, PLATE_Z)], {0: 3.5, 1: 2.4, 2: 2.5, 3: 3.0})
# rear box, with the tray's panel set back under it at the rear
REAR_PANEL_Z = 42.0
ROUND = [(DEPTH - 7.0, H), (DEPTH - 3.6, H - .9), (DEPTH - 1.2, H - 3.0), (DEPTH, H - 6.5)]  # the rear edge of the top
BOX = fillet([(GROOVE[1], PLATE_Z), (GROOVE[1], H), *ROUND, (DEPTH, REAR_PANEL_Z), (290.5 - .01, REAR_PANEL_Z), (290.5 - .01, PLATE_Z)],
             {0: 3.0, 1: 3.0, len(ROUND) + 4: 3.0})

# ---------------------------------------------------------------- keyboard
# The keys stand on a plane 1.5 mm under the deck, (x, v, h): v up the slope from y = 0, h off it.
KB_TILT = TILT
ZK = Z0 - 1.5 / math.cos(TILT)
U = 19.05
TRAVEL = 4.0
KEY_GAP = 0.8
KEY_TOP = 11.5
KEY_SKIRT = -1.0
WELL_FLOOR = -6.0
WELL_GAP = 0.3
DISH = 0.6
ROW_V = [104.2 - i * U for i in range(5)]
ROW_LIFT = (0.8, 0.2, 0.0, 0.4, 1.2)  # the rows' sculpture: how much higher than the home row
ROW_TILT = (-7.0, -4.0, -1.0, 2.0, 4.0)  # of the caps' tops against the key plane, degrees, rear edge up
MAIN_X, CURSOR_X, PAD_X = -222.2, 80.0, 145.0


def keyplane(v, h=0.0):
    return v * math.cos(KB_TILT) - h * math.sin(KB_TILT), ZK + v * math.sin(KB_TILT) + h * math.cos(KB_TILT)


_L = "QWERTYUIOPASDFGHJKLZXCVBNM"
_main = (
    (0, (("ESC", 1),) + tuple((c, 1) for c in "1234567890") + (("MINUS", 1), ("EQUALS", 1), ("BACKQUOTE", 1), ("BACKSPACE", 1.5))),
    (0, (("TAB", 1.5),) + tuple((c, 1) for c in "QWERTYUIOP") + (("LBRACKET", 1), ("RBRACKET", 1), (None, 1), ("DELETE", 1))),
    (0, (("CTRL", 1.75),) + tuple((c, 1) for c in "ASDFGHJKL") + (("SEMICOLON", 1), ("QUOTE", 1), (None, 1.75), ("BACKSLASH", 1))),
    (0, (("LSHIFT", 1.25), ("INTL_LEFT", 1)) + tuple((c, 1) for c in "ZXCVBNM") + (("COMMA", 1), ("PERIOD", 1), ("SLASH", 1), ("RSHIFT", 1.5))),
    (1.25, (("ALT", 1.5), ("SPACE", 9), ("CAPS_LOCK", 1.5))),
)
_cursor = ((("HELP", 1.5), ("UNDO", 1.5)), (("INSERT", 1), ("UP", 1), ("CLR_HOME", 1)), (("LEFT", 1), ("DOWN", 1), ("RIGHT", 1)))
_pad = ((("KP_LPAREN", 1), ("KP_RPAREN", 1), ("KP_DIVIDE", 1), ("KP_MULTIPLY", 1)), (("KP_7", 1), ("KP_8", 1), ("KP_9", 1), ("KP_MINUS", 1)),
        (("KP_4", 1), ("KP_5", 1), ("KP_6", 1), ("KP_PLUS", 1)), (("KP_1", 1), ("KP_2", 1), ("KP_3", 1)), (("KP_0", 2), ("KP_PERIOD", 1)))

# name, row (for the top's tilt), x and v of the node, outline in the key plane about the node [(x, v), ...] counterclockwise
KEYS = []


def _box(w, d):
    a, b = w / 2 - KEY_GAP / 2, d / 2 - KEY_GAP / 2
    return [(-a, -b), (a, -b), (a, b), (-a, b)]


for _r, (_off, _row) in enumerate(_main):
    _x = MAIN_X + _off * U
    for _n, _w in _row:
        if _n:
            KEYS.append((_n, _r, _x + _w * U / 2, ROW_V[_r], _box(_w * U, U)))
        _x += _w * U
for _x0, _rows in ((CURSOR_X, _cursor), (PAD_X, _pad)):
    for _r, _row in enumerate(_rows):
        _x = _x0
        for _n, _w in _row:
            KEYS.append((_n, _r, _x + _w * U / 2, ROW_V[_r], _box(_w * U, U)))
            _x += _w * U
# Return: one unit wide beside the brackets, 1.75 in the home row, about the middle of its upper part
_g = KEY_GAP / 2
_rx = MAIN_X + 14 * U
KEYS.append(("RETURN", 1, _rx, ROW_V[1], [(-1.25 * U + _g, -1.5 * U + _g), (U / 2 - _g, -1.5 * U + _g), (U / 2 - _g, U / 2 - _g),
                                         (-U / 2 + _g, U / 2 - _g), (-U / 2 + _g, -U / 2 - _g), (-1.25 * U + _g, -U / 2 - _g)]))
KEYS.append(("KP_ENTER", 3, PAD_X + 3.5 * U, ROW_V[3] - U / 2, _box(U, 2 * U)))
assert len(KEYS) == 85 and len({k[0] for k in KEYS}) == 85

# wells, in the key plane: outlines counterclockwise
_m = WELL_GAP
_t, _a, _b = ROW_V[0] + U / 2 + _m, MAIN_X - _m, MAIN_X + 15.5 * U + _m
WELLS = [
    [(_a, ROW_V[3] - U / 2 - _m), (MAIN_X + 1.25 * U - _m, ROW_V[3] - U / 2 - _m), (MAIN_X + 1.25 * U - _m, ROW_V[4] - U / 2 - _m),
     (MAIN_X + 13.25 * U + _m, ROW_V[4] - U / 2 - _m), (MAIN_X + 13.25 * U + _m, ROW_V[3] - U / 2 - _m),
     (MAIN_X + 13.75 * U + _m, ROW_V[3] - U / 2 - _m), (MAIN_X + 13.75 * U + _m, ROW_V[2] - U / 2 - _m), (_b, ROW_V[2] - U / 2 - _m),
     (_b, _t), (_a, _t)],
    [(CURSOR_X - _m, ROW_V[2] - U / 2 - _m), (CURSOR_X + 3 * U + _m, ROW_V[2] - U / 2 - _m), (CURSOR_X + 3 * U + _m, _t), (CURSOR_X - _m, _t)],
    [(PAD_X - _m, ROW_V[4] - U / 2 - _m), (PAD_X + 4 * U + _m, ROW_V[4] - U / 2 - _m), (PAD_X + 4 * U + _m, _t), (PAD_X - _m, _t)],
]

# ---------------------------------------------------------------- the ledge: (x, u, w), u up its slope from the ridge's front
F_TRAVEL = 2.0
F_U = (3.5, 21.7)  # the function keys' band
F_X0, F_PITCH, F_GAP, F_SHEAR = -221.6, 29.5, 1.0, 18.0  # lower left corner of F1; the upper edge is shifted right by the shear
F_TOP, F_BOTTOM, F_FLOOR = 0.4, -3.5, -6.5
F_ROUND = 3.0  # of a key's lower left corner


def ledge(u, w=0.0):
    return RIDGE_Y + u * math.cos(LEDGE_TILT) - w * math.sin(LEDGE_TILT), LEDGE_Z + u * math.sin(LEDGE_TILT) + w * math.cos(LEDGE_TILT)


def ledge_u(y):
    return (y - RIDGE_Y) / math.cos(LEDGE_TILT)


FKEYS = [("F%d" % (i + 1), F_X0 + i * F_PITCH + (F_PITCH - F_GAP) / 2 + F_SHEAR / 2, sum(F_U) / 2) for i in range(10)]
F_W = F_PITCH - F_GAP
# the label: lower edge, upper edge (x0, x1), u0, u1
BADGE = ((122.5, 214.0), (133.0, 224.5), ledge_u(RIDGE_Y + 23), ledge_u(RIDGE_Y + 33))
BADGE_SPLIT = 179.0  # where the lighter half ends, on the lower edge
LED_FLOPPY = (200.5, ledge_u(RIDGE_Y + 12.75), 12.0, 1.5)  # x, u, length, width
ICON = (223.0, ledge_u(RIDGE_Y + 16))
LED_POWER = (-220.2, 13.5 / math.cos(TILT), 11.5, 1.4)  # on the deck: x, v

# ---------------------------------------------------------------- top of the rear box
VENT = (-224.5, 224.5, 190.0)  # x0, x1, front edge; open at the rear
VENT_PITCH = 6.8  # along x; the slats run at 45 degrees, to the right going back
VENT_DEPTH = 3.0
REAR_RIBS = 3.5  # the slats' ends go this far down the rear, painted

# ---------------------------------------------------------------- right end: the drive
SLOT_Y, SLOT_Z = (171.5, 265.0), (37.2, 41.0)  # the opening a disk goes through
SLOT_RIM = (170.2, 266.2, 33.0, 42.2, 2.0)  # the long recess around it: y0, y1, z0, z1, depth
SLOT_DEPTH = 97.5  # of the opening, from the recess
SCOOP = (198.0, 237.8, 24.1, 46.2, 2.0, 6.5)
BEZEL_STEP = (0.9, 0.7)  # the frame round both: its width and depth
FLAP = 2.5  # the dust flap, behind the opening
BUTTON = (242.9, 256.0, 24.4, 29.7, 4.7)  # eject: y0, y1 of its lower edge, z0, z1, shear of the upper edge to the rear
BUTTON_OUT, BUTTON_TRAVEL, BUTTON_HOLE, BUTTON_LEN = 2.0, 2.5, 7.0, 5.0
DISK = (90.0, 94.0, 3.3)
DISK_AT = (HW - SLOT_RIM[4] - 1.0 - DISK[1] / 2, sum(SLOT_Y) / 2, sum(SLOT_Z) / 2)  # middle of a disk that is in
DRIVE_ICON = (281.8, 37.0)

# ---------------------------------------------------------------- left end
PORTS_L = (168.6, 285.0, 23.8, 10.0)  # the cutout under the plate: y0, y1, its upper edge, depth
MIDI = ((264.9, 17.2), (241.4, 17.2), 8.4)  # out, in, radius
CART = (170.6, 226.2, 9.2, 20.9, 14.0)  # y0, y1, z0, z1, depth behind the cutout's wall

# ---------------------------------------------------------------- rear, x of the model (seen from behind, +x is on the left)
REAR_Y = 290.5
DSUB = ((188.8, 14.2, 53.0, "Modem"), (122.1, 14.2, 53.0, "Printer"), (67.9, 14.2, 45.0, "Hard Disk"))  # x, z, width over the flange
DSUB_H = 12.5
DIN = ((30.5, 20.5, 9.3, "Floppy Disk"), (-53.5, 19.5, 8.5, "Monitor"))
SWITCH = (-109.5, -80.6, 27.5, 35.5)
INLET = (-172.5, -142.0, 19.0, 40.5)
RESET = (-191.5, -184.0, 12.5, 18.5)

# ---------------------------------------------------------------- underside
FEET = ((-208.0, 40.0), (208.0, 40.0), (-208.0, 270.0), (208.0, 270.0))
FOOT_R = 7.0
UNDER_LABEL = (-105.0, 105.0, 143.0, 199.0)
UNDER_SLOTS = ((-200, 200, 206, 238), (-215, 195, 113, 139), (-8, 98, 17, 43), (-188, -38, 17, 43))  # x0, x1, y0, y1
JOY_RECESS = (149.0, 215.0, 31.0, 90.0)  # painted: the mouse and joystick ports are under the keypad

# ---------------------------------------------------------------- legends, UK
LEGENDS = {
    "ESC": ("word", ["Esc"]), "TAB": ("word", ["Tab"]), "CTRL": ("word", ["Control"]), "LSHIFT": ("word", ["Shift"]), "RSHIFT": ("word", ["Shift"]),
    "ALT": ("word", ["Alternate"]), "CAPS_LOCK": ("word", ["Caps Lock"]), "BACKSPACE": ("word", ["Backspace"]), "DELETE": ("word", ["Delete"]),
    "RETURN": ("return",), "HELP": ("word", ["Help"]), "UNDO": ("word", ["Undo"]), "INSERT": ("word", ["Insert"]), "CLR_HOME": ("word", ["Clr", "Home"]),
    "KP_ENTER": ("word", ["Enter"]), "SPACE": ("none",),
    "UP": ("arrow", "^"), "DOWN": ("arrow", "v"), "LEFT": ("arrow", "<"), "RIGHT": ("arrow", ">"),
    "1": ("two", "!", "1"), "2": ("two", '"', "2"), "3": ("two", "£", "3"), "4": ("two", "$", "4"), "5": ("two", "%", "5"),
    "6": ("two", "^", "6"), "7": ("two", "&", "7"), "8": ("two", "*", "8"), "9": ("two", "(", "9"), "0": ("two", ")", "0"),
    "MINUS": ("two", "_", "-"), "EQUALS": ("two", "+", "="), "BACKQUOTE": ("two", "¯", "`"),
    "LBRACKET": ("two", "{", "["), "RBRACKET": ("two", "}", "]"), "SEMICOLON": ("two", ":", ";"), "QUOTE": ("two", "@", "'"),
    "BACKSLASH": ("two", "~", "#"), "INTL_LEFT": ("two", "|", "\\"), "COMMA": ("two", "<", ","), "PERIOD": ("two", ">", "."), "SLASH": ("two", "?", "/"),
    "KP_LPAREN": ("one", "("), "KP_RPAREN": ("one", ")"), "KP_DIVIDE": ("one", "/"), "KP_MULTIPLY": ("one", "*"), "KP_MINUS": ("one", "-"),
    "KP_PLUS": ("one", "+"), "KP_PERIOD": ("one", "."),
}
for _c in _L:
    LEGENDS[_c] = ("letter", _c)
for _c in "0123456789":
    LEGENDS["KP_" + _c] = ("one", _c)
assert set(LEGENDS) == {k[0] for k in KEYS}
