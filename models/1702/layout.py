"""Shared dimensions, in mm. X right, Y back (0 = the front of the bezel), Z up
from the table. +X is on the right seen from the front."""

# The picture, as minimarc's SCREEN_SIZE: its plane, middle and half size
SCREEN_Y, SCREEN_Z = 26.0, 203.0
SCREEN = (136.0, 102.0)
SCREEN_R = 12.0
GLASS_DEPTH, GLASS_MARGIN = 4.0, 2.0

SIZE = (380.0, 362.0, 388.0)  # overall: width, height with feet and top grille, depth
HW, SLEEVE_HW = 190.0, 185.5  # the bezel stands out from the sleeve at the sides
BASE, TOP = 4.0, 350.0
SEAM_Y, SLEEVE_Y = 26.0, 191.0  # the bezel's seam and the sleeve's rear edge

# Loops of the dark surround, from the front in: half width, z0, z1, y, corner radius
SURROUND = (184.3, 68.4, 342.8)
STEP_Y = 1.5
STEPS = ((168.5, 82.5, 325.0, 1.5, 3.0),  # the outer band's inner edge
         (158.5, 90.5, 317.5, 13.5, 3.0), (148.0, 96.0, 310.5, 13.5, 5.0),  # the second band
         (146.0, 97.6, 308.4, 21.0, 7.0),  # the lip
         (142.0, 99.6, 306.4, 23.5, 9.0))  # the opening the glass fills

# Below the bezel, as (y, z): the logo strip slopes from APEX under the bezel's edge out to LIP
NOTCH_Z, APEX, LIP = 63.8, (10.5, 60.8), (0.3, 42.5)
CHIN_Z, CHIN_Z0 = 37.0, 10.2  # under the lip, and the door's foot
DOOR_Y, JACK_Y = 9.5, 2.5
DOOR = (-184.0, 121.0, 11.4, 35.3)
JACKS = (122.6, 187.0, 11.4, 35.3)  # the panel beside the door, which stands out from it
FRONT_RCA = ((134.4, 25.3, "yellow", "VIDEO"), (152.2, 25.3, "white", "AUDIO"))
LOGO = (-57.5, 56.2, 44.0, 61.4)  # the metal plate, upright on a boss that stands out of the slope
LOGO_Y = 1.0
WINDOW = (33.0, 46.4, 44.0, 61.4)  # the dark field on it
STRIPES = (7.6, 30.8, 46.0, 59.9)
STRIPE_BAR = .72  # of the pitch, the rest is plate
LED = (39.7, 54.0, 3.6, 1.4)  # centre x, z, width, height
PLINTH = (92.2, 153.0, 45.1, 59.1)
MODEL = (94.0, 151.2, 46.5, 57.7)
BUTTON = (157.6, 174.0, 45.1, 56.9)
POWER_TEXT = (166.6, 43.6)

# The sides: ribs and the handle's recess
RIBS = (245.0, 297.0, 12)  # z0, z1, count
HANDLE = (87.0, 167.5, 252.0, 290.0, 13.0)  # y0, y1, z0, z1, depth

# The grille on top, a wedge: half width, y0, y1 where it is highest, how far it goes on, rise
GRILLE = (150.0, 75.0, 222.0, 8.0, 12.0)
GRILLE_PITCH = 6.4
BLOCK = (152.0, 189.0, 236.0, 327.0, 358.0)  # the cover's raised top: half width, y0, y1, z0, z1

# The rear cover: y, half width, z0, z1, corner radius
COVER = ((191.0, 185.0, 6.0, 348.0, 5.0), (197.0, 185.0, 6.0, 348.0, 5.0), (197.0, 181.0, 18.0, 340.0, 8.0), (236.0, 180.5, 19.0, 335.0, 8.0),
         (266.0, 180.0, 20.0, 316.0, 9.0), (268.0, 180.0, 36.0, 315.0, 9.0), (284.0, 180.0, 38.0, 305.0, 9.0), (286.0, 180.0, 66.0, 304.0, 9.0),
         (310.0, 179.0, 70.0, 291.0, 12.0), (312.0, 177.0, 72.0, 289.0, 10.0))
WALL_Y, TIERS = 312.0, (285.0, 267.0)
NECK = (92.0, 112.0, 284.0, 88.0, 118.0, 279.0, 388.0)  # base half width, z0, z1; face; its y

# On the back, seen from there: -x, z
RATING = (-62.6, 62.6, 135.0, 243.0)
PLATE = (-164.0, -102.0, 164.0, 276.0)
PLATE_SCALE = 0.94  # of the print, which is drawn for a plate 66 mm wide
FCC = (100.0, 161.0, 154.0, 210.0)
REAR_RCA = ((134.2, 252.0, "white"), (149.2, 218.0, "yellow"), (116.1, 218.0, "red"))  # x, z
SWITCH = (132.6, 196.0)
SCREWS = ((136.0, 285.0, 2.8), (142.0, 136.0, 3.4), (-142.0, 136.0, 3.4))
GROMMET = (0.0, 52.0)


def strip_y(z):
    """The logo strip's depth at a height."""
    return LIP[0] + (z - LIP[1]) * (APEX[0] - LIP[0]) / (APEX[1] - LIP[1])


FEET = ((165.0, 33.0, 11.0, 8.0), (120.0, 262.0, 9.0, 23.0))  # |x|, y, radius, where its top is
