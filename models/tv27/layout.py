"""Shared dimensions, in mm: a Grundig Super Color 8236 (1981/82), 760 x 520 x 450.
X right seen from the front, Y back (0 = the middle of the footprint), Z up from
what it stands on."""

SIZE = (760.0, 520.0, 450.0)  # width, height, depth over the rear hood
HW, FRONT, BACK = 380.0, -225.0, 225.0
TOP = 520.0
WRAP_Y = (-219.0, 100.0)  # the wood wrap, behind the front mask
WRAP_R = 5.0
MASK_R = 3.0  # the front mask's outer edge
PLINTH = (-290.0, 290.0, -192.0, 84.0, 26.0)  # x0, x1, y0, y1, height: set in, dark
BODY_Z = 26.0

# The picture, on the tube's curved face: middle, half size, corner radius
SCREEN_X, SCREEN_Z = -66.0, 268.0
SCREEN = (259.0, 195.0)
SCREEN_R = 20.0
TUBE_R = 1050.0  # the face's radius
GLASS_Y = FRONT + 7.0  # the glass at the picture's middle
SCREEN_BACK = 1.5  # Screen lies this far behind the glass edge band

# The dark surround, from the front in: half width, half height, corner radius.
# Depths follow the tube's face except the first two.
OPENING = (298.0, 232.0, 22.0)  # the mask's edge, at FRONT
LIP = (294.0, 228.0, 20.0, 4.0)  # the silver lip's inner edge, 4 mm in
STEP = (288.0, 222.0, 18.0, 6.0)  # a dark ledge, then the band slopes to the glass
GLASS = (270.0, 204.0, 42.0)  # where the dark band meets the glass
EDGE = (259.0, 195.0, 20.0)  # the glass outside the picture

# The column right of the tube: x0, x1, z0, z1
PANEL = (242.0, 368.0, 458.0, 498.0)  # black control panel, 2 mm in
GRILLE = (242.0, 368.0, 68.0, 454.0)  # slats, 3 mm in
GRILLE_PITCH = 12.5
BADGE = (242.0, 368.0, 40.0, 64.0)  # a dark strip, silver letters
RECESS = 2.5
DISPLAY = (250.0, 292.0, 468.0, 490.0)  # the red channel window
BUTTON = (332.0, 348.0, 469.0, 487.0)  # mains button, 2 mm proud
KEYS = (298.0, 326.0, 468.0, 490.0)  # 2 x 2 small keys
LED = (358.0, 478.0, 2.2)  # x, z, radius
TRIM = (506.5, 520.0)  # the bright strip along the top of the mask

# The back: panel, then a hood over the tube's neck
REAR_Y = 94.0
HOOD0 = (272.0, 205.0, 40.0)  # half width, half height, corner radius at REAR_Y
HOOD1 = (150.0, 118.0, 30.0)  # at BACK
HOOD_X, HOOD_Z = -66.0, 268.0
AERIAL = (250.0, 160.0, 7.0)  # x (seen from the front), z, radius
LABEL = (222.0, 352.0, 60.0, 110.0)

# Colours, sRGB
WALNUT = (0x4a, 0x2c, 0x17)
WALNUT_DARK = (0x2e, 0x1a, 0x0e)
SILVER = (0x98, 0x95, 0x8d)
TEX = 2048
