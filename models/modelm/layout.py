"""Shared dimensions, in mm. X right, Y back (0 = front edge), Z up (0 = table). Legs folded."""
import math

W, DEPTH = 487.0, 207.0
HW = W / 2
BOTTOM_Z = 1.5  # underside of the case; the feet reach the table
Z_FRONT, Z_REAR = 19.0, 46.0  # the top plane over y = 0 and y = DEPTH, before the rounding
SLOPE = (Z_REAR - Z_FRONT) / DEPTH
TILT = math.atan(SLOPE)
END_R = 7.0  # rounding of the left and right ends
SEAM_Z = 6.5  # the upper shell's lower edge; the tray is set in under it
TRAY = (7.0, 6.0, 2.0)  # how far the tray is set in at the ends, the front and the rear


def top(y):
    return Z_FRONT + SLOPE * y


def fillet(poly, radii):
    """The polygon with the corners in radii (index: radius) rounded, in steps of at most 18 degrees."""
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
        k = max(2, math.ceil(abs(d) / math.radians(10) - 1e-6))
        out += [(c[0] + r * math.cos(a0 + d * j / k), c[1] + r * math.sin(a0 + d * j / k)) for j in range(k + 1)]
    return out


# side outline of the upper shell (y, z): top plane, round rear, flat underside at the seam, round lip
_corners = [(0.0, top(0.0)), (DEPTH, top(DEPTH)), (DEPTH, SEAM_Z), (0.0, SEAM_Z)]
PROFILE = fillet(_corners, {0: 5.5, 1: 7.0, 2: 1.5, 3: 4.5})  # the upper shell: round lip, round rear
# the walk from the top plane's rear end round the rear, underside and lip to its front end: (y, z, w), w the length so far
_i = max(range(len(PROFILE)), key=lambda i: PROFILE[i][0] - PROFILE[i - 1][0])  # PROFILE[_i - 1] -> PROFILE[_i] is the top plane
_walk = PROFILE[_i:] + PROFILE[:_i]
UNROLL = []
_w = 0.0
for _k, _p in enumerate(_walk):
    if _k:
        _w += math.hypot(_p[0] - _walk[_k - 1][0], _p[1] - _walk[_k - 1][1])
    UNROLL.append((_p[0], _p[1], _w))
UNROLL_LEN = _w
TOP_Y = (UNROLL[-1][0], UNROLL[0][0])  # the flat part of the top: front and rear end
H = max(p[1] for p in PROFILE)
Y_MID, Z_MID = DEPTH / 2, 22.0  # the ends are rounded by shrinking the outline about this point


def shrink(y, z, d):
    """A point of the outline, at a station where the end's rounding has taken d off every side."""
    return Y_MID + (y - Y_MID) * (1 - 2 * d / DEPTH), Z_MID + (z - Z_MID) * (1 - 2 * d / 41.0)


LEAN = 3.0  # the ends lean in by this at 40 mm over the groove


def lean(x, z):
    """x of a point of an end, which leans in above the groove between the shells."""
    w = max(0.0, min(1.0, (abs(x) - (HW - END_R)) / END_R))
    return x - math.copysign(LEAN * w * max(0.0, min(1.0, (z - 12.0) / 36.0)), x)


def bottom_w(y):
    """Where the underside's y is on the walk."""
    a = next(p for p in UNROLL if abs(p[1] - SEAM_Z) < 1e-6)
    return a[2] + a[0] - y


# ---------------------------------------------------------------- the sunken panel and the curved bed
# The panel round the keys is a section of a cylinder, like the key plate under it. `a` is the length along it
# from its front edge; the keys stand on it and move along its normal.
PANEL_Y = (20.0, 164.0)
PANEL_HW = 229.0
PANEL_STEP = (9.0, 0.5)  # under the top plane at its front and rear edge, where the ramp from the rim ends
RAMP = 4.0  # the slope from the rim down to the panel, in plan
BED_R = 580.0
_e0, _e1 = (PANEL_Y[0], top(PANEL_Y[0]) - PANEL_STEP[0]), (PANEL_Y[1], top(PANEL_Y[1]) - PANEL_STEP[1])
_c = math.hypot(_e1[0] - _e0[0], _e1[1] - _e0[1])
_h = math.sqrt(BED_R ** 2 - _c ** 2 / 4)
BED_C = ((_e0[0] + _e1[0]) / 2 - (_e1[1] - _e0[1]) / _c * _h, (_e0[1] + _e1[1]) / 2 + (_e1[0] - _e0[0]) / _c * _h)
TH0 = math.asin((_e0[0] - BED_C[0]) / BED_R)
PANEL_A = 2 * math.asin(_c / 2 / BED_R) * BED_R  # its length along the arc


def bed_angle(a):
    """The tilt of the bed at a, about X: positive leans the top towards the user."""
    return TH0 + a / BED_R


def bed(a, d=0.0):
    """(y, z) of the point d under the bed at a."""
    t = bed_angle(a)
    return BED_C[0] + (BED_R + d) * math.sin(t), BED_C[1] - (BED_R + d) * math.cos(t)


# ---------------------------------------------------------------- keys
U = 19.05
TRAVEL = 4.0
KEY_GAP = 0.8
KEY_TOP = 13.0  # over the bed, at the top's middle
TOP_SLOPE = 0.12  # the top's front edge is higher than its rear: fall per mm to the rear
KEY_SKIRT = -1.0
WELL_FLOOR = 6.2  # under the bed
WELL_GAP = 1.0
WELL_REAR = 2.2  # behind the rearmost row of a well
DISH = 0.5
# top of a cap against its foot: left and right, front, rear
TOP_INSET = (2.9, 2.7, 1.5)
MAIN_X = -11.5 * U
NAV_X, PAD_X = MAIN_X + 15.5 * U, MAIN_X + 19 * U
ROW0_A = 5.0  # front edge of the bottom row
ROW_A = [ROW0_A + (6.5 if r == 0 else 5.5 - r) * U for r in range(6)]  # middle of F row, numbers, QWERTY, home, ZXC, bottom

GREY, PEARL = "grey", "pearl"
_g, _p = GREY, PEARL
_rows = (
    (0, [("ESC", 1, _g), (None, 1), ("F1", 1, _p), ("F2", 1, _p), ("F3", 1, _p), ("F4", 1, _p), (None, .5), ("F5", 1, _g), ("F6", 1, _g), ("F7", 1, _g),
         ("F8", 1, _g), (None, .5), ("F9", 1, _p), ("F10", 1, _p), ("F11", 1, _p), ("F12", 1, _p), (None, .5), ("PRINT_SCREEN", 1, _g),
         ("SCROLL_LOCK", 1, _g), ("PAUSE", 1, _g)]),
    (1, [("BACKQUOTE", 1, _p)] + [(c, 1, _p) for c in "1234567890"] + [("MINUS", 1, _p), ("EQUALS", 1, _p), ("BACKSPACE", 2, _g), (None, .5),
                                                                      ("INSERT", 1, _g), ("HOME", 1, _g), ("PAGE_UP", 1, _g), (None, .5),
                                                                      ("NUM_LOCK", 1, _g), ("KP_DIVIDE", 1, _g), ("KP_MULTIPLY", 1, _g), ("KP_MINUS", 1, _g)]),
    (2, [("TAB", 1.5, _g)] + [(c, 1, _p) for c in "QWERTYUIOP"] + [("LBRACKET", 1, _p), ("RBRACKET", 1, _p), ("BACKSLASH", 1.5, _p), (None, .5),
                                                                  ("DELETE", 1, _g), ("END", 1, _g), ("PAGE_DOWN", 1, _g), (None, .5),
                                                                  ("KP_7", 1, _p), ("KP_8", 1, _p), ("KP_9", 1, _p)]),
    (3, [("CAPS_LOCK", 1.75, _g)] + [(c, 1, _p) for c in "ASDFGHJKL"] + [("SEMICOLON", 1, _p), ("QUOTE", 1, _p), ("RETURN", 2.25, _g), (None, 4),
                                                                        ("KP_4", 1, _p), ("KP_5", 1, _p), ("KP_6", 1, _p)]),
    (4, [("LSHIFT", 2.25, _g)] + [(c, 1, _p) for c in "ZXCVBNM"] + [("COMMA", 1, _p), ("PERIOD", 1, _p), ("SLASH", 1, _p), ("RSHIFT", 2.75, _g), (None, 1.5),
                                                                   ("UP", 1, _g), (None, 1.5), ("KP_1", 1, _p), ("KP_2", 1, _p), ("KP_3", 1, _p)]),
    (5, [("LCTRL", 1.5, _g), (None, 1), ("LALT", 1.5, _g), ("SPACE", 7, _p), ("RALT", 1.5, _g), (None, 1), ("RCTRL", 1.5, _g), (None, .5),
         ("LEFT", 1, _g), ("DOWN", 1, _g), ("RIGHT", 1, _g), (None, .5), ("KP_0", 2, _p), ("KP_PERIOD", 1, _p)]),
)
# name, x and a of the node, width and depth of the foot's cell, colour
KEYS = []
for _r, _row in _rows:
    _x = MAIN_X
    for _k in _row:
        if _k[0]:
            KEYS.append((_k[0], _x + _k[1] * U / 2, ROW_A[_r], _k[1] * U, U, _k[2]))
        _x += _k[1] * U
KEYS.append(("KP_PLUS", PAD_X + 3.5 * U, (ROW_A[2] + ROW_A[3]) / 2, U, 2 * U, GREY))
KEYS.append(("KP_ENTER", PAD_X + 3.5 * U, (ROW_A[4] + ROW_A[5]) / 2, U, 2 * U, GREY))
assert len(KEYS) == 101 and len({k[0] for k in KEYS}) == 101

# wells: (x0, x1, a0, a1), each the keys' cells and WELL_GAP more
_m = WELL_GAP
_ra = lambda r0, r1: (ROW_A[r1] - U / 2 - _m, ROW_A[r0] + U / 2 + WELL_REAR)  # rows r0 (rear) to r1 (front)
_w = lambda u0, u1, r0, r1: (MAIN_X + u0 * U - _m, MAIN_X + u1 * U + _m, *_ra(r0, r1))
WELLS = [_w(0, 1, 0, 0), _w(2, 6, 0, 0), _w(6.5, 10.5, 0, 0), _w(11, 15, 0, 0), _w(15.5, 18.5, 0, 0),
         _w(0, 15, 1, 4), _w(0, 1.5, 5, 5), _w(2.5, 12.5, 5, 5), _w(13.5, 15, 5, 5),
         _w(15.5, 18.5, 1, 2), _w(16.5, 17.5, 4, 4), _w(15.5, 18.5, 5, 5), _w(19, 23, 1, 5)]
# rows 4 and 5 of a block are one hole: no wall between them
for _i2 in (6, 7, 8, 11):
    _x0, _x1, _a0, _a1 = WELLS[_i2]
    WELLS[_i2] = (_x0, _x1, _a0, _a1 + _m)

# ---------------------------------------------------------------- on the panel and the rim
LOCK = (PAD_X - 2.5, PAD_X + 4 * U - 4.5, ROW_A[0] - 10.0, ROW_A[0] + 11.0)  # the lock-light label: x0, x1, a0, a1
LOCK_RIM = (PAD_X - 4.0, ROW_A[0] - 12.0)  # right of and behind this the rim comes forward to carry the label
LOCK_LIFT = 3.0  # that plate's rear edge stands this far over the rim, so it faces the user more
LOCK_NAMES = (("Num", "Lock"), ("Caps", "Lock"), ("Scroll", "Lock"))
LED = (6.0, 1.8, 3.0, 3.2)  # a light: length, width, from its cell's left edge, from the label's front edge
BADGE = (-189.5, 185.5, 13.4, 9.2, 0.4)  # the oval: x, y, half axes, how proud
CABLE = (-106.0, 20.0, 3.0, 28.0)  # x, z, radius, length of the stub
PLUG = (15.0, 10.0, 10.0)  # the SDL plug's body: width, height, how far out
FEET = ((-205.5, 16.0, 5.0), (205.5, 16.0, 5.0))  # cork: x, y, radius
PADS = ((-203.5, 173.0, 8.0), (203.5, 173.0, 8.0))  # what it rests on at the rear with the legs folded: x, y, side
LEGS = ((-220.5, 105.0, 186.0, 20.0), (220.5, 105.0, 186.0, 20.0))  # folded flat in the tray, painted: x, y0, y1, width
UNDER_LABEL = (-59.5, 59.5, 73.0, 130.0)  # x0, x1, y0, y1
SCREWS = ((222.5, 195.0), (66.5, 195.0), (-103.5, 195.0), (-220.5, 195.0))  # recesses, painted
SLOTS = ((159.5, 6.5), (29.5, 6.5), (-39.5, 6.5), (-163.0, 6.5))  # at the tray's front edge, painted: 12 x 4

# ---------------------------------------------------------------- texture charts: name -> (column, row, texels per mm) at 4096
TEX = 4096
CHART_TOP = (64, 30, 8.0)  # x, y of the rim; the panel by its points' y
CHART_KEYS = (64, 1740, 8.0)  # x, a
CHART_WRAP = (40, 2975, 4.0)  # x, w of UNROLL
WRAP_ROWS = 1090
CHART_END = ((2100, 2975, 4.0), (2100, 3200, 4.0))  # right and left end: y, z
SWATCH = {"cable": (3100, 3000), "rubber": (3300, 3000), "case": (3500, 3000), "badge": (3700, 3000), "cork": (3900, 3000)}
CHART_FRONT = {"PRINT_SCREEN": (3000, 3250), "PAUSE": (3450, 3250)}  # the fronts of the caps with print on them
FRONT_S = 20.0
KEYS_A = 150.0  # the keys' chart shows a from 0 to this


def uv_top(x, y):
    c, r, s = CHART_TOP
    return (c + (x + HW) * s) / TEX, 1 - (r + (DEPTH - y) * s) / TEX


def uv_key(x, a):
    c, r, s = CHART_KEYS
    return (c + (x + HW) * s) / TEX, 1 - (r + (KEYS_A - a) * s) / TEX


def uv_wrap(x, w):
    c, r, s = CHART_WRAP
    return (c + (x + HW) * s) / TEX, 1 - (r + w * WRAP_ROWS / UNROLL_LEN) / TEX


def uv_end(side, y, z):
    c, r, s = CHART_END[side]
    return (c + y * s) / TEX, 1 - (r + (50 - z) * s) / TEX


def uv_front(name, x, z):
    c, r = CHART_FRONT[name]
    return (c + (x + 10) * FRONT_S) / TEX, 1 - (r + (KEY_TOP + 1 - z) * FRONT_S) / TEX


def lock_lift(x, a):
    """How far the lock-light plate is over the rim's plane at (x, a)."""
    if x < LOCK_RIM[0] - 1e-6 or a < LOCK_RIM[1]:
        return 0.0
    return LOCK_LIFT * (a - LOCK_RIM[1]) / (PANEL_A - LOCK_RIM[1])


def uv_swatch(name, p, q):
    c, r = SWATCH[name]
    return (c + 50 + p) / TEX, 1 - (r + 50 + q) / TEX


# ---------------------------------------------------------------- legends
LEGENDS = {
    "ESC": ("word", ["Esc"]), "TAB": ("word", ["Tab"]), "CAPS_LOCK": ("word", ["Caps Lock"]), "LSHIFT": ("word", ["Shift"]), "RSHIFT": ("word", ["Shift"]),
    "LCTRL": ("word", ["Ctrl"]), "RCTRL": ("word", ["Ctrl"]), "LALT": ("green", ["Alt"]), "RALT": ("green", ["Alt"]),
    "BACKSPACE": ("word", ["Backspace"]), "RETURN": ("word", ["Enter"]), "SPACE": ("none",),
    "PRINT_SCREEN": ("word", ["Print", "Screen"]), "SCROLL_LOCK": ("word", ["Scroll", "Lock"]), "PAUSE": ("word", ["Pause"]),
    "INSERT": ("word", ["Insert"]), "HOME": ("word", ["Home"]), "PAGE_UP": ("word", ["Page", "Up"]),
    "DELETE": ("word", ["Delete"]), "END": ("word", ["End"]), "PAGE_DOWN": ("word", ["Page", "Down"]),
    "UP": ("arrow", "^"), "DOWN": ("arrow", "v"), "LEFT": ("arrow", "<"), "RIGHT": ("arrow", ">"),
    "BACKQUOTE": ("two", "~", "`"), "1": ("two", "!", "1"), "2": ("two", "@", "2"), "3": ("two", "#", "3"), "4": ("two", "$", "4"),
    "5": ("two", "%", "5"), "6": ("two", "^", "6"), "7": ("two", "&", "7"), "8": ("two", "*", "8"), "9": ("two", "(", "9"), "0": ("two", ")", "0"),
    "MINUS": ("two", "_", "-"), "EQUALS": ("two", "+", "="), "LBRACKET": ("two", "{", "["), "RBRACKET": ("two", "}", "]"),
    "BACKSLASH": ("two", "|", "\\"), "SEMICOLON": ("two", ":", ";"), "QUOTE": ("two", '"', "'"), "COMMA": ("two", "<", ","),
    "PERIOD": ("two", ">", "."), "SLASH": ("two", "?", "/"),
    "NUM_LOCK": ("word", ["Num", "Lock"]), "KP_DIVIDE": ("one", "/"), "KP_MULTIPLY": ("one", "*"), "KP_MINUS": ("one", "-"), "KP_PLUS": ("one", "+"),
    "KP_ENTER": ("word", ["Enter"]), "KP_PERIOD": ("pad", ".", "Del"), "KP_0": ("pad", "0", "Ins"), "KP_1": ("pad", "1", "End"),
    "KP_2": ("pad", "2", "v"), "KP_3": ("pad", "3", "PgDn"), "KP_4": ("pad", "4", "<"), "KP_5": ("pad", "5", ""), "KP_6": ("pad", "6", ">"),
    "KP_7": ("pad", "7", "Home"), "KP_8": ("pad", "8", "^"), "KP_9": ("pad", "9", "PgUp"),
}
for _c in "QWERTYUIOPASDFGHJKLZXCVBNM":
    LEGENDS[_c] = ("letter", _c)
for _n in range(1, 13):
    LEGENDS["F%d" % _n] = ("word", ["F%d" % _n])
FRONT = {"PRINT_SCREEN": "SysRq", "PAUSE": "Break"}  # printed in green on the front of the cap
assert set(LEGENDS) == {k[0] for k in KEYS}, set(LEGENDS) ^ {k[0] for k in KEYS}
