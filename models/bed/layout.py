"""Shared dimensions, in metres. X to the room (the wall is at -X), Y to the foot, Z up."""

BOX = (-0.49, 0.49, -1.04, 1.04, 0.0, 0.95)

# Frame. The mattress lies on the rails, flush with them, so the duvet has
# room to hang on the room side.
MATTRESS = (-0.472, 0.428, -0.998, 0.998, 0.30, 0.49)
MATTRESS_R = 0.06  # corners seen from above
MATTRESS_EDGE = 0.03
BOARD = 0.022
POST = 0.04
POST_X = (BOX[0], MATTRESS[1] + 0.018 - POST)  # x0 of the two posts at each end
Y_HEAD, Y_FOOT = BOX[2], BOX[3] - POST  # y0 of the posts
RAIL_Z = (0.16, 0.30)
FOOT_Z = 0.62  # top of the foot posts
FOOT_BOARD = (0.16, 0.585)
HEAD_Z = 0.90
HEAD_RAIL = (0.79, 0.87)
HEAD_LOW = (0.16, 0.47)
HEAD_SLATS, HEAD_SLAT_W, HEAD_SLAT_T = 7, 0.07, 0.014
SLATS, SLAT_W, SLAT_T = 12, 0.07, 0.018
LEDGE = 0.022
BEVEL = 0.004

# Duvet, flat: x0, x1, y0, y1. It hangs to +X and over the foot.
DUVET = (MATTRESS[0] + 0.004, MATTRESS[1] + 0.17, -0.93, MATTRESS[3] - 0.04)
DUVET_GRID = 0.0125
DUVET_GAP = 0.03  # its thickness
PILLOW = (0.60, 0.50)  # across the bed, along it
PILLOW_GRID = 0.01
DUVET_LOW = (42, 78)  # quads across and along in the exported mesh
PILLOW_LOW = (21, 18)

# Atlas, in pixels of a 2048 texture, y down: x0, y0, x1, y1.
TEX = 2048
UV_DUVET = (4, 4, 904, 1632)
UV_DUVET_UNDER = (912, 780, 1182, 1308)
UV_PILLOW = ((912, 4, 1392, 404), (1400, 4, 1880, 404), (912, 412, 1272, 712), (1280, 412, 1640, 712))  # 1 top, 2 top, 1 back, 2 back
UV_MATTRESS = (1648, 412, 2044, 772)
UV_WOOD = ((1190, 780, 2044, 2044), (4, 1640, 1182, 2044), (912, 1316, 1182, 1632))
WOOD_PX = 560  # per metre
