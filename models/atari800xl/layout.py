"""Shared dimensions, in mm. X right, Y back (0 = front edge), Z up (0 = table)."""
import math

W, DEPTH, H = 375.0, 218.0, 60.0  # H is the case from the table, feet included; the keys stand higher
HW = W / 2
BOTTOM_Z = 3.5  # underside of the tray; the feet reach the table
CHAMFER = 5.0  # the ends: every edge of the side outline is cut back by this
END_X = HW - CHAMFER  # where the chamfer starts
TOP_Z = 60.0  # the level rear part

# The brown bezel is a plane rising from the front edge; (x, u, w) is its frame, u up the slope, w off it.
TILT = math.radians(11.75)
Z0 = 30.79  # height of the bezel plane over y = 0
BREAK_Y = 140.4  # where the bezel meets the level top, which is also where brown meets beige
# The keys stand on a flatter plane, (x, v, h), which is 1 mm under the bezel at the well's front edge.
KB_TILT = math.radians(9.5)
ZK = 31.74


def bezel(u, w=0.0):
    """Bezel frame to the table's (y, z)."""
    return u * math.cos(TILT) - w * math.sin(TILT), Z0 + u * math.sin(TILT) + w * math.cos(TILT)


def keyplane(v, h=0.0):
    return v * math.cos(KB_TILT) - h * math.sin(KB_TILT), ZK + v * math.sin(KB_TILT) + h * math.cos(KB_TILT)


def bezel_u(y):
    """u of the bezel point seen at y from above."""
    return y / math.cos(TILT)


def key_v(y):
    return y / math.cos(KB_TILT)


# Outline from the side (y, z), up the front, over the top and down the rear. The first two faces after the seam
# and the slope are brown. Each edge must outlast the ends' inset by CHAMFER (see LEARNINGS).
SEAM_Z = 16.5
PROFILE = [(6.5, BOTTOM_Z), (1.0, 9.5), (0.0, SEAM_Z), (0.0, Z0), (BREAK_Y, TOP_Z), (176.0, TOP_Z),
           (213.0, TOP_Z), (218.0, 55.5), (218.0, 8.0), (211.0, BOTTOM_Z)]
BROWN_EDGES = (2, 3)  # edges of PROFILE, by their first point
SIDE_BAND = 6.2  # how far the brown shell reaches down the ends, under the slope
SEAM = ((0.0, 16.5), (82.0, 27.0), (152.0, 26.0), (218.0, 26.0))  # the joint of the two shells on the ends

# ---------------------------------------------------------------- keyboard
U = 19.05
ROW_P = 19.3  # rows, along the key plane
TRAVEL = 3.5
KEY_GAP = 0.75  # between neighbours
KEY_TOP = 12.6  # height of a cap's top above the key plane
KEY_SKIRT = -1.5  # its lower edge
WELL_FLOOR = -6.0
WELL_GAP = 1.1
DISH = 0.7
KB_X0 = -168.1  # left edge of every row
KB_W = 15.25 * U
ROW_V = [key_v(116.3 - 1.9) - i * ROW_P for i in range(4)]  # row centres, number row first
SPACE_V = ROW_V[3] - ROW_P
SPACE_X = (-107.9, 59.2)
ROW_TILT = (-8.0, -5.0, -1.0, 1.0, 0.0)  # of the caps' tops against the key plane, degrees, rear edge up; last is the space bar

_rows = (
    (("ESC", 1.25),) + tuple((c, 1) for c in "1234567890") + (("LESS", 1), ("GREATER", 1), ("DELETE", 1), ("BREAK", 1)),
    (("TAB", 1.75),) + tuple((c, 1) for c in "QWERTYUIOP") + (("MINUS", 1), ("EQUALS", 1), ("RETURN", 1.5)),
    (("CONTROL", 2),) + tuple((c, 1) for c in "ASDFGHJKL") + (("SEMICOLON", 1), ("PLUS", 1), ("ASTERISK", 1), ("CAPS", 1.25)),
    (("LSHIFT", 2.5),) + tuple((c, 1) for c in "ZXCVBNM") + (("COMMA", 1), ("PERIOD", 1), ("SLASH", 1), ("RSHIFT", 1.75), ("INVERSE", 1)),
)
KEYS = []  # name, row, x of the middle, v of the middle, width
for _r, _row in enumerate(_rows):
    _x = KB_X0
    for _n, _w in _row:
        KEYS.append((_n, _r, _x + _w * U / 2, ROW_V[_r], _w * U - KEY_GAP))
        _x += _w * U
    assert abs(_x - KB_X0 - KB_W) < 1e-6
KEYS.append(("SPACE", 4, sum(SPACE_X) / 2, SPACE_V, SPACE_X[1] - SPACE_X[0]))
KEY_D = ROW_P - KEY_GAP
assert len(KEYS) == 57 and len({k[0] for k in KEYS}) == 57

# the well, in the key plane: the main block, and the space bar's part in front of it
WELL = (KB_X0 - WELL_GAP, KB_X0 + KB_W + WELL_GAP, ROW_V[3] - ROW_P / 2 - WELL_GAP + 0.3, ROW_V[0] + ROW_P / 2 + WELL_GAP)
WELL_SPACE = (SPACE_X[0] - 1.6, SPACE_X[1] + 2.6, SPACE_V - ROW_P / 2 - WELL_GAP + 0.3)

# legends: (kind, ...) drawn in make_textures.py
LEGENDS = {
    "ESC": ("small", ["ESC"]), "BREAK": ("small", ["BREAK"]), "DELETE": ("small", ["DELETE", "BACK", "SPACE"]),
    "RETURN": ("small", ["RETURN"]), "CAPS": ("small", ["CAPS"]), "LSHIFT": ("small", ["SHIFT"]), "RSHIFT": ("small", ["SHIFT"]),
    "TAB": ("tab",), "CONTROL": ("boxed", "CONTROL"), "INVERSE": ("inverse",), "SPACE": ("none",),
    "1": ("two", "!", "1"), "2": ("two", '"', "2"), "3": ("two", "#", "3"), "4": ("two", "$", "4"), "5": ("two", "%", "5"),
    "6": ("two", "&", "6"), "7": ("two", "'", "7"), "8": ("two", "@", "8"), "9": ("two", "(", "9"), "0": ("two", ")", "0"),
    "LESS": ("word", "CLEAR", "<"), "GREATER": ("word", "INSERT", ">"),
    "MINUS": ("arrow", "^", "_", "-"), "EQUALS": ("arrow", "v", "|", "="),
    "PLUS": ("arrow", "<", "\\", "+"), "ASTERISK": ("arrow", ">", "^", "*"),
    "SEMICOLON": ("two", ":", ";"), "COMMA": ("two", "[", ","), "PERIOD": ("two", "]", "."), "SLASH": ("two", "?", "/"),
}
for _c in "QWERTYUIOPASDFGHJKLZXCVBNM":
    LEGENDS[_c] = ("letter", _c)

# ---------------------------------------------------------------- console keys, in the bezel's frame
CONSOLE_TRAVEL = 1.5
CON_X = (145.0, 163.2)
CON_D = 18.5
CON_TOP = 1.2  # how far a cap stands off the bezel
CON_FLOOR = -5.0
CONSOLE = [(n, bezel_u(y)) for n, y in (("RESET", 116.45), ("OPTION", 96.85), ("SELECT", 77.7), ("START", 58.6), ("HELP", 39.4))]
CHANNEL = (144.2, 164.0, 4.4, bezel_u(138.7))  # x0, x1, u0, u1
TRIMS = ((4.9, bezel_u(27.2)), (bezel_u(126.8), bezel_u(138.2)))  # the fixed metal blocks at the ends of the row
STRIP = (165.8, 181.8)  # the glossy strip with the names
STRIP_X = 173.0
STRIP_H = 0.5  # the smoked window stands off the bezel
STRIP_U = (0.5, bezel_u(139.6))
LABELS = [(n, bezel_u(y)) for n, y in (("RESET", 116.5), ("OPTION", 97.5), ("SELECT", 78.2), ("START", 59.0), ("HELP", 39.8), ("POWER", 17.8))]
LED = (172.4, bezel_u(28.4), 2.0)  # x, u, radius
LED_LENS = 3.6  # radius of the dark red window around it

# ---------------------------------------------------------------- top
BADGE = (-164.5, -116.0, 150.0, 158.5, 0.4)  # x0, x1, y0, y1, height
DOOR = (-39.0, 38.0, 151.5, 174.2, 2.6, 1.4)  # x0, x1, y0, y1, depth, width of the rounded lip
DOOR_SPLIT = 161.6
# slots: through the wall under the top's edge and up over the chamfer
SLOT_W, SLOT_Z, SLOT_IN = 3.2, 51.0, 5.8
REAR_SLOTS = [0.7 - 23 * 7.31 + i * 7.31 for i in range(47)]
SIDE_SLOTS = [142.6 + i * 7.6 for i in range(9)]

# ---------------------------------------------------------------- rear, x of the model (seen from behind, +x is on the left)
REAR_IN = 2.5  # the panel under the slotted band is set back
REAR_Z = 40.0
REAR_HX = 179.5
SIO = (122.0, 153.0, 12.0, 27.0)  # x0, x1, z0, z1
PBI = (6.0, 97.0, 0.5, 21.0)  # the parallel bus cover, which hangs below the tray
MONITOR = (-8.0, 22.0, 8.5)  # x, z, radius
TV = (-59.0, 22.0, 5.0)
POWER = (-130.0, 22.0, 8.5)
SWITCH = (-165.5, -154.0, 12.0, 30.0)
ROCKER = (0.3, 2.6)  # how far its lower and its upper edge stand off the rear panel when off
ROCKER_PIVOT = (sum(SWITCH[:2]) / 2, DEPTH - REAR_IN - 2.0, sum(SWITCH[2:]) / 2)
ROCKER_TURN = 2 * math.atan((ROCKER[1] - ROCKER[0]) / (SWITCH[3] - SWITCH[2] - 2))  # to on

# ---------------------------------------------------------------- right end
JOY_PANEL = (82.0, 152.0, 9.0, 29.0, 1.5)  # y0, y1, z0, z1, depth
JOY = ((87.0, 106.5), (127.5, 147.5))  # y of the two ports
JOY_Z = (11.5, 22.5)

# ---------------------------------------------------------------- underside (guessed: no photo)
FEET = ((-165.0, 16.0), (165.0, 16.0), (-165.0, 200.0), (165.0, 200.0))
FOOT_R = 7.0
SCREWS = ((-170.0, 40.0), (170.0, 40.0), (-170.0, 180.0), (170.0, 180.0), (0.0, 30.0), (0.0, 195.0))
UNDER_LABEL = (-45.0, 45.0, 95.0, 150.0)
UNDER_VENTS = (-150.0, 150.0, 165.0, 4.0, 5)  # x0, x1, first y, pitch, count
