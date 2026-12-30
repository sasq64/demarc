"""Sizes of the shell's parts and their places in the paint atlas, shared by
build_shell.py and shell_textures.py. Metres; atlas rectangles in pixels."""

import plan

X0, X1, Y0, Y1, Z0, Z1 = plan.ROOM
CELL = 0.3

WALLPAPER_W = 0.53  # one length, and the texture's repeat both ways
FLOOR_TILE = (0.96, 1.92)  # eight boards across, along Y
BOARD = 0.12

# Door, seen from the room: hinges at the high-x side.
DOOR_X0, DOOR_X1, DOOR_H = plan.DOOR
FRAME = 0.030  # frame left visible around the leaf
CASING_W, CASING_D = 0.058, 0.012
CASING_LAP = 0.010  # how far the casing covers the frame
LEAF_D = 0.016  # leaf's face in front of the wall
LEAF_Z0 = 0.022
SILL_H, SILL_D = 0.018, 0.030
HANDLE_Z, KEY_Z, BACKSET = 1.03, 0.955, 0.052
PLATE = (0.040, 0.170, 0.004)  # width, height, thickness
HINGES_Z = (0.26, 1.76)

MOULD = 0.028
SWITCH = (0.27, 1.05)  # x on the back wall, z
SOCKETS = (("right", 0.90, 0.20), ("right", 0.82, 0.20), ("front", -0.05, 0.20))  # wall, along, z
UNIT = 0.080  # switch and socket fronts
UNIT_D = 0.012
WELL_R, WELL_D = 0.0195, 0.010

LAMP = (0.0, 0.0)
GLOBE_R, GLOBE_DROP = 0.20, 0.38  # globe's centre below the ceiling
RUG = ((-0.08, -0.62), 0.70, 1.40, 4.0)  # centre, width, length, turn in degrees
RUG_T = plan.RUG_T

ATLAS = 2048
PAD = 16
# name: x, y, w, h
REGIONS = {
    "rug": (16, 16, 512, 1024),
    "door": (560, 16, 448, 1200),
    "ceiling": (1056, 32, 512, 512),  # wraps: padded with its own far side
    "globe": (1040, 592, 544, 272),
    "switch": (1616, 16, 192, 192),
    "socket": (1840, 16, 192, 192),
    "plate": (1616, 240, 64, 256),
    "lever": (1712, 240, 128, 64),
    "hinge": (1872, 240, 32, 128),
    "cup": (1712, 336, 128, 64),
    "cord": (1936, 240, 16, 128),
    "dark": (1984, 240, 32, 32),
    "bulb": (1872, 400, 96, 96),
    "white": (1712, 432, 128, 64),
    "leafedge": (1616, 528, 416, 24),
    "fringe": (1616, 576, 128, 64),
    "casing": (16, 1072, 512, 64),  # along 1.1 m, used by all three members
    "skirting": (16, 1152, 512, 64),  # along 1.2 m, repeated
    "moulding": (16, 1232, 512, 32),
    "sill": (560, 1232, 448, 40),
}
CASING_LEN, SKIRT_LEN, MOULD_LEN = 1.1, 1.2, 1.2
