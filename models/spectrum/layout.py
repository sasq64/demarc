"""Shared dimensions, in mm. X right, Y back (0 = front edge), Z up (0 = table)."""
import math

W, DEPTH, H = 233.0, 144.0, 30.0  # H is from the table, with the feet
HW = W / 2
FOOT_H = 1.6

# The upper shell, faceplate and keys are laid out flat in the plate's frame (y along the slope, z across it)
# and tilted as a whole; the base tray under it is a wedge too, of a smaller angle.
TILT = math.radians(4.5)
FRONT_Z = 13.0  # height of the case's top plane above the table at the front edge
PLATE_Z = 17.0  # top of the faceplate; the Keyboard node sits here
CASE_Z = 15.4  # the case under the faceplate, which is a sheet lying on it
SPLIT_Z = (4.2, 11.5)  # from the table, front and rear: the lower edge of the shell, which overhangs the base
TOP_Z = 21.2  # the raised rear part; the moulded logo stands LOGO_H above it
LOGO_H = 0.4
EDGE_R = 3.2  # rounding of the left and right ends
LEAN_Z = 17.0
LEAN = 0.0006  # how the raised rear narrows above LEAN_Z, per mm of height
PLATE = (112.9, 3.6, 99.4, 8.0, 1.5)  # faceplate: half width, y0, y1, rear and front corner radius
TOP_MID = 123.3  # a row of vertices inside the flat top
RISER = (99.0, 107.0)  # y of the slanted face, which flares forward round the faceplate's rear corners
BASE_IN = 1.8  # how far the base is set in under the lip
BASE_REAR = 143.2

def to_world(y, z):
    """Plate frame to the table's."""
    c, s = math.cos(TILT), math.sin(TILT)
    return y * c - (z - CASE_Z) * s, FRONT_Z + y * s + (z - CASE_Z) * c


def to_plate(y, z):
    c, s = math.cos(TILT), math.sin(TILT)
    return y * c + (z - FRONT_Z) * s, CASE_Z + (z - FRONT_Z) * c - y * s


# outline of the shell from the side (y, z) in the plate's frame, up the front and back over the top;
# front and rear lean so that they stand upright once tilted, and the first and last point are the lower edge;
# every edge of a rounding must outlast an inset of EDGE_R, or the ends' outline crosses itself and the boolean drops faces;
# the two points at LEAN_Z are where the ends' lean starts
PROFILE = [to_plate(0, SPLIT_Z[0]), (-0.31, 11.4), (0.3, 13.4), (1.9, 14.86), (3.3, 15.34), (4.0, CASE_Z), (99.7, CASE_Z),
           (101.15, LEAN_Z), (102.95, 19.0), (104.22, 20.4), (105.8, TOP_Z), (TOP_MID, TOP_Z), (141.4, TOP_Z),
           (143.6, 20.2), (144.45, 18.2), (144.4, LEAN_Z), to_plate(DEPTH, SPLIT_Z[1])]

TRAVEL = 2.5
KEY_D = 10.0  # front to back
KEY_H = 4.0  # above the faceplate
KEY_TAPER = 0.8  # how much narrower the top is, each side
KEY_SKIRT = 3.4  # below it
HOLE = 0.6  # gap around a key
POCKET = 6.5  # depth of the holes
ROW_Y = (83.8, 63.6, 43.3, 22.8)

KEYS = []  # name, row, x, width
_p = 20.24
for i, c in enumerate("1234567890"):
    KEYS.append((c, 0, -98.9 + i * _p, 15.0))
for i, c in enumerate("QWERTYUIOP"):
    KEYS.append((c, 1, -88.9 + i * _p, 15.0))
for i, c in enumerate("ASDFGHJKL"):
    KEYS.append((c, 2, -84.1 + i * _p, 15.0))
KEYS.append(("ENTER", 2, -84.1 + 9 * _p, 15.0))
KEYS.append(("CAPS_SHIFT", 3, -97.0, 20.3))
for i, c in enumerate("ZXCVBNM"):
    KEYS.append((c, 3, -73.9 + i * 20.4, 15.0))
KEYS.append(("SYMBOL_SHIFT", 3, 69.2, 15.0))
KEYS.append(("SPACE", 3, 94.4, 25.0))
assert len(KEYS) == 40 and len({k[0] for k in KEYS}) == 40

# legends: above the key (lines of (text, colour)), on it, below it
NUM = {  # colour line, white line, red symbol, red below, ink quadrants of the block (tl tr bl br)
    "1": ("BLUE", "EDIT", "!", "DEF FN", "0100"), "2": ("RED", "CAPS LOCK", "@", "FN", "1000"),
    "3": ("MAGENTA", "TRUE VIDEO", "#", "LINE", "1100"), "4": ("GREEN", "INV.VIDEO", "$", "OPEN #", "0001"),
    "5": ("CYAN", "<", "%", "CLOSE #", "0101"), "6": ("YELLOW", "v", "&", "MOVE", "1001"),
    "7": ("WHITE", "^", "'", "ERASE", "1101"), "8": ("", ">", "(", "POINT", "0000"),
    "9": ("", "GRAPHICS", ")", "CAT", None), "0": ("BLACK", "DELETE", "_", "FORMAT", None)}
LET = {  # green above, red symbol, white keyword, red below
    "Q": ("SIN", "<=", "PLOT", "ASN"), "W": ("COS", "<>", "DRAW", "ACS"), "E": ("TAN", ">=", "REM", "ATN"),
    "R": ("INT", "<", "RUN", "VERIFY"), "T": ("RND", ">", "RAND", "MERGE"), "Y": ("STR $", "AND", "RETURN", "["),
    "U": ("CHR $", "OR", "IF", "]"), "I": ("CODE", "AT", "INPUT", "IN"), "O": ("PEEK", ";", "POKE", "OUT"),
    "P": ("TAB", '"', "PRINT", "\u00a9"),
    "A": ("READ", "STOP", "NEW", "~"), "S": ("RESTORE", "NOT", "SAVE", "|"), "D": ("DATA", "STEP", "DIM", "\\"),
    "F": ("SGN", "TO", "FOR", "{"), "G": ("ABS", "THEN", "GOTO", "}"), "H": ("SQR", "^", "GOSUB", "CIRCLE"),
    "J": ("VAL", "-", "LOAD", "VAL $"), "K": ("LEN", "+", "LIST", "SCREEN $"), "L": ("USR", "=", "LET", "ATTR"),
    "Z": ("LN", ":", "COPY", "BEEP"), "X": ("EXP", "\u00a3", "CLEAR", "INK"), "C": ("L PRINT", "?", "CONT", "PAPER"),
    "V": ("L LIST", "/", "CLS", "FLASH"), "B": ("BIN", "*", "BORDER", "BRIGHT"), "N": ("IN KEY $", ",", "NEXT", "OVER"),
    "M": ("PI", ".", "PAUSE", "INVERSE")}

LOGO = (-105.5, 127.2, 85.5)  # left, baseline, width of the moulded "sinclair"
# its blocks, in mm at that width: x0, x1, y0, y1
_s = lambda a, b: [(a, b, 5.42, 7.7), (a, b, 2.72, 4.98), (a, b, 0, 2.28)]
LOGO_RECTS = (_s(0, 13.6) + [(0, 2.9, 4.9, 5.5), (10.7, 13.6, 2.2, 2.8)]
              + [(15.4, 18.0, 0, 7.7), (15.4, 18.0, 9.0, 10.9)]
              + [(18.8, 33.0, 5.1, 7.7), (18.8, 21.4, 0, 7.7), (30.4, 33.0, 0, 7.7)]
              + [(34.8, 47.8, 5.1, 7.7), (34.8, 47.8, 0, 2.6), (34.8, 37.4, 0, 7.7)]
              + [(49.3, 51.9, 0, 10.9)]
              + _s(52.8, 66.7) + [(64.1, 66.7, 0, 7.7), (52.8, 55.4, 0, 2.8)]
              + [(67.5, 70.1, 0, 7.7), (67.5, 70.1, 9.0, 10.9)]
              + [(71.0, 73.6, 0, 7.7), (71.0, 85.5, 5.6, 7.7)])
NAME = (-105.5, 120.2, 3.5)  # left, baseline, cap height of "ZX Spectrum"
RAINBOW = (83.5, 0.385, 3.9)  # x of the red stripe's left edge at the front edge, dx/dy, width of a stripe

# rear, x of each opening's middle
DC_X, MIC_X, EAR_X, TV_X = 97.2, -34.6, -49.1, -94.7
EDGE = (6.0, 87.5)
LABEL_Z = 13.2  # baseline of the moulded labels
SOCKET_Z = 8.0
BOARD_Y = 139.0  # rear edge of the circuit board, inside the slot
# underside
FEET = ((96.5, 107.0, 110.0, 124.0), (-107.6, -97.4, 110.0, 124.0), (87.3, 101.6, 7.1, 16.8), (-101.8, -87.9, 7.0, 17.5))
SCREWS = ((-1.3, 134.8), (106.6, 92.6), (-106.9, 92.0), (106.6, 7.6), (-106.9, 8.5))
VENTS = (106.3, 111.0, 86.3, 7.4, 10)  # x0, x1, first y, pitch, count
SPEAKER = (86.6, 18.7, 11.0)
PANEL = (-94.7, -49.6, 97.9, 124.0)
