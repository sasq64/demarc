"""Shared dimensions, in mm. X right, Y back (0 = the front face), Z up from
the table. +X is on the right seen from the front."""

# The picture, as minimarc's SCREEN_SIZE: its plane, middle and half size
SCREEN_Y, SCREEN_Z = 20.0, 150.0
SCREEN = (113.0, 84.75)
SCREEN_R = 10.0
GLASS_DEPTH, GLASS_MARGIN = 4.0, 3.0

SIZE = (327.0, 367.0, 290.0)  # published: width, depth, height
DEPTH = 355.5  # of the case in the side photo
LEAN = 4.1  # degrees the real hood leans back, which lifts its top to 290; ours is upright

# The hood around the tube: half width, z0, z1, corner radius
HOOD = (163.5, 18.0, 283.0, 12.5)
HOOD_Y = 121.0  # its depth
SEAM_Y = 27.0  # where the front piece ends
EDGE = (6.5, 12.0)  # rounding of the front edge: across the face, in depth
RECESS = (123.5, 53.0, 242.0, 4.0)  # mouth of the funnel: half width, z0, z1, radius
ROLL = (1.7, 4.0)  # the face rolls into it: from this far outside, with this radius
OPENING = (119.0, 61.5, 238.5, 4.0)  # where it meets the tube's gasket
OPENING_Y = 14.0
GASKET = 2.5  # its width, and how deep it goes to the glass

# The body behind it tapers to the back
BACK_Y = DEPTH
BODY_R = 11.0
BODY_Z0 = 51.0  # its lower edge at the back
BODY_Z0_FRONT = 36.0


def half_width(y):
    return 157.5 - 28.0 * (y - HOOD_Y) / (BACK_Y - HOOD_Y)


def bottom(y):
    return BODY_Z0_FRONT + (BODY_Z0 - BODY_Z0_FRONT) * (y - HOOD_Y) / (BACK_Y - HOOD_Y)


def top(y):
    return 257.5 - 35.5 * (y - HOOD_Y) / (BACK_Y - HOOD_Y)


# The base: y0, y1, half width at each, top
BASE = (33.0, 322.5, 135.5, 123.0, 52.0)
FEET = (2.0, 9.0)  # height, half size
NOTCH = (90.0, 67.0)  # in the body's back, over the sockets: half width, top

BADGE = (-132.5, -6.0, 31.5, 46.5, 12.2)  # x0, x1, z0, z1, slant
LED = (105.0, 35.0, 5.0, 2.6)  # centre x, z, width, height

# Wheels on the right side, behind the hood: y, radius, x0, x1, each z
KNOB = (124.0, 11.8, 150.0, 161.5)
KNOBS = ((117.0, "Brightness"), (84.5, "Contrast"), (53.5, "On/Volume"))

# Vents, painted. On each side: y0, y1 and the z of each row
SIDE_VENT = (240.5, 308.5, ((177.0, 199.0), (151.5, 173.5), (126.0, 148.0)))
PITCH, SLOT = 4.0, 2.0
# On the back, seen from there: blocks |x| from..to, rows of z
BACK_VENT = (21.0, 109.0, ((190.6, 211.0), (163.4, 183.7), (74.4, 93.9)))
BACK_PITCH, BACK_SLOT = 5.0, 2.6
PLATE = (-107.5, 108.0, 98.8, 158.5)  # the rating plate, in (-x, z)

# The socket panel at the back of the base, in (-x, z)
PANEL = (-87.5, 85.0, 11.0, 59.2)
INLET = (-67.7, -36.0, 32.2, 54.4)
GROMMET = (-6.6, 15.6, 36.7, 57.9)
TRIMS = ((-38.9, "V.Lin"), (-24.1, "V.Size"), (-11.4, "V.Hold"), (1.6, "H.Position"), (18.8, "H.Hold"))
TRIM_Z, TRIM_TEXT_Z = 23.5, 15.1
POWER_Z, VIDEO_Z = 43.3, 46.0
SCREW = (-94.7, 24.0)
