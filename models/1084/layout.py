"""Shared dimensions, in mm. X right, Y back (0 = the control strip's face), Z
up from the table. +X is on the right seen from the front."""

# The picture, as minimarc's SCREEN_SIZE: its plane, middle and half size
SCREEN_Y, SCREEN_Z = 24.0, 174.5
SCREEN = (136.0, 102.0)
SCREEN_R = 10.9
GLASS_DEPTH, GLASS_MARGIN = 4.0, 3.0

# Cross sections of the case: y at the bottom and top, half width, z0, z1, inset
FRONT = 2.5
SEAM_Y = 65.0
HUMP_Y = 171.0
BACK = (345.0, 350.0)  # y of the back wall's bottom and top
BACK_Z = (15.0, 237.5)


def half_width(y):
    if y < SEAM_Y:
        return 173.2 + (178.0 - 173.2) * (y - FRONT) / (SEAM_Y - FRONT)
    return 178.0 - 17.0 * (y - SEAM_Y) / (347.0 - SEAM_Y)


def bottom(y):
    return 21.5 - 9.5 * (y - FRONT) / 39.5 if y < 42 else 12.0 + (y - 42) / 101.0


def top(y):
    if y <= SEAM_Y:
        return 314.5 + 3.5 * (y - FRONT) / (SEAM_Y - FRONT)
    if y <= HUMP_Y:
        return 318.0 - 7.5 * (y - SEAM_Y) / (HUMP_Y - SEAM_Y)
    return 294.5 - 57.0 * (y - HUMP_Y - 1) / (350.0 - HUMP_Y - 1)


# Loops of the front, from the groove in: half width, z0, z1
GROOVE = (166.2, 48.8, 301.7)
FRAME = (163.2, 52.0, 298.8)
OPENING = (144.2, 66.8, 284.0)

STRIP = (175.2, 22.8, 49.3)  # half width, z0, z1
DOOR = (-54.0, 118.0)
BUTTON = (118.0, 143.5)
DOOR_Z0 = 20.0
BADGE = (-167.0, -122.0, 28.3, 38.8)
LOGO = (-30.5, 31.0, 33.0)  # x0, x1, centre z
LED = (130.0, 44.6, 5.8, 3.2)  # centre x, z, width, height
POWER_Z, POWER_SIGN_Z = 34.8, 29.4

# The rear
RECESS = (142.9, 65.5, 138.0, 58.0, 320.0)  # mouth's half width and top, the panel's, its y
BOX = (88.3, 70.0, 216.0, 77.0, 84.0, 197.0, 398.0)  # base half width, z0, z1; face; its y
RCA = ((84.0, 50.7, "red"), (91.6, 37.8, "yellow"), (76.6, 37.8, "white"))
DIN = ((53.7, 38.5, 8), (33.3, 38.5, 6))
SWITCHES = ((103.1, 34.4), (-53.1, 34.7))
SCREW = (96.3, 50.6)
SCART = (-11.0, 37.3, 55.0, 19.0)
KNOBS = ((-71.5, 40.5), (-89.0, 40.5), (-125.0, 40.5))
TABS = ((-62.3, 41.0), (-80.4, 41.0), (-98.5, 41.0), (-116.0, 41.0))
PANEL_LINE = (133.0, 18.5, 55.0)
HANDLES = (115.0, 138.0, 298.0, 307.0)  # |x|, z

PITCH = 5.0  # of every row of vents
VENT = 2.2  # their width
SIDE_ROWS = [87.3 + 4.9 * i for i in range(17)]
JACK = (308.0, 99.6)  # headphones, on the left only: y, z

FOOT = (161.5, 44.0, 78.0)  # front bar: half width, y0, y1
REAR_FEET = (110.0, 152.0, 245.0, 283.0)

# Stickers on the back, seen from there: -x, z
LABELS = ((-19.0, 23.5, 103.0, 133.0), (-30.5, 28.5, 170.0, 184.0), (-152.0, -103.0, 68.5, 86.0))
