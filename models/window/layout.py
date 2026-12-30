"""Shared dimensions, in metres, in the model's own frame: the origin is the
middle of the wall opening on the wall's inner face, X right, Y out to the
street, Z up."""

import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "room"))
import plan

O = plan.WINDOW[0]
HW, HH = plan.WINDOW[2][0] / 2, plan.WINDOW[2][1] / 2
WALL = plan.WALL
FLOOR, CEIL = plan.ROOM[4] - O[2], plan.ROOM[5] - O[2]
ROOM_X = (plan.ROOM[0] - O[0], plan.ROOM[1] - O[0])
ROOM_Y0 = plan.ROOM[2] - O[1]
SEAT = tuple(a - b for a, b in zip(plan.SEAT, O))
LIMIT_X = (ROOM_X[0], 0.62)  # curtains and rod stay between these
LIMIT_Y = -0.16  # nothing reaches further into the room

# Frame and sashes. Depths are y of the faces seen from the room.
FRAME_Y = 0.135
FRAME_W = 0.045
POST_W = 0.070
SASH_Y = 0.152
SASH_W = 0.049  # with the 4 mm gap to the frame
GLASS_Y = 0.175
SILL_Z = (-HH - 0.018, -HH + 0.012)  # underside, top
SILL_Y = -0.045
SILL_EAR = 0.06  # how far the board passes the opening at each side
HANDLE_Z = -0.05
BLIND = (0.085, HH - 0.035, 0.018)  # y, z, radius of the roll

# Curtains: x of the outer and inner edge, flat width, folds.
ROD_Y, ROD_Z, ROD_R = -0.092, 0.74, 0.011
ROD_X = (-0.80, 0.565)
CURTAINS = {"Curtain_L": (-0.78, -0.38, 0.86, 5, 11), "Curtain_R": (0.60, 0.38, 0.60, 4, 23)}
FOLD_MAX = 0.026  # the folds' amplitude, to clear the sill board
CURTAIN_Z = (ROD_Z + 0.035, SILL_Z[0] - 0.008)
PRINT = (860, 1420)  # the cloth's print, 1 mm per pixel

# Radiator: the panel, and the box of plan.RADIATOR that it stays inside.
RAD = (plan.RADIATOR[0] - O[0], plan.RADIATOR[1] - O[0], plan.RADIATOR[2] - O[2], plan.RADIATOR[3] - O[2], plan.RADIATOR[4])
RAD_X = (RAD[0] + 0.01, RAD[1] - 0.11)
RAD_PITCH = 0.039
VALVE = (RAD[1] - 0.085, -0.040, RAD[3] - 0.045)  # its body; the head points to +X
RETURN = (RAD[1] - 0.085, -0.040, RAD[2] + 0.045)

CACTUS = (-0.31, 0.045)
CAR = (0.20, 0.04, 28)  # x, y, turn in degrees

# The street. Z of the roadway, then bands of y.
STREET_Z = FLOOR - 3.0
KERB = 0.12
GARDEN_Y = (WALL, 3.3)
HEDGE_Y = (3.3, 3.9)
HEDGE_H = 1.15
PAVE_Y = (3.9, 5.9)
ROAD_Y = (5.9, 12.4)
PAVE2_Y = (12.4, 14.2)
FLATS = (-34.0, 6.0, 20.0, 9.3)  # x0, x1, y of the front, height
FLATS_UNIT = 10.0
VILLA = (10.0, 19.0, 22.0, 30.0)
WORLD_R = 95.0
# Lanterns: x, y, z of the light, and y of the post.
LAMP_A = (-6.6, 6.4, 1.3, 5.6)
LAMP_B = (4.0, 12.0, 1.3, 12.8)
LAMP_STEP = 30.0
SODIUM = (1.0, 0.42, 0.08)  # linear RGB

# Nominal pixels per metre in the 2048 atlases, before packing.
DENS = 720
STREET_DENS = 36
SIZE = 2048
STREET_SIZE = 1024
