"""Shared dimensions, in mm, each lamp in its own frame: Z up, the origin as the README says.
Profiles are (r, h, material of the span that starts here), anticlockwise seen with r to the right."""

import math

NODES = ("Pendant", "Table_Lamp", "Floor_Lamp", "Stair_Light")
# where each stands in the file, metres; the first three 0.35 from a wall at y = 0, the stair light on it
STAND = {"Pendant": (-1.0, 0.35, 2.25), "Table_Lamp": (0.0, 0.35, 0.50), "Floor_Lamp": (0.7, 0.35, 0.0), "Stair_Light": (1.3, 0.0, 1.30)}
BULB = {"Pendant": (0, 0, -800), "Table_Lamp": (0, 0, 380), "Floor_Lamp": (0, 0, 1450), "Stair_Light": (0, 120, 0)}
BULB_CLEAR = 30.0  # nothing is nearer the bulb's place than this

# Pendant: canopy, chain, cap and socket, and the leaded glass shade
P_CANOPY = [(7, -34, "brass"), (22, -31, "brass"), (50, -21, "brass"), (58, -8, "brass"), (58, 0, "")]
P_CHAIN = (-37.0, -657.0)  # from the canopy's eye to the cap's
LINK = (20.0, 11.0, 9.0, 2.5)  # half length, half length of the straight, half width, wire radius
P_SHADE = [(210, -900), (214, -850), (208, -810), (188, -762), (150, -722), (95, -694), (38, -678)]  # rim to top
P_WALL = 2.5
P_CAP = [(46, -684, "brass"), (42, -673, "brass"), (15, -668, "brass"), (9, -659, "brass"), (0, -659, "")]
P_SOCKET = [(0, -745, "black"), (20, -745, "black"), (20, -700, "brass"), (24, -696, "brass"), (34, -682, "")]
P_GORES = 16
P_RINGS = (-722.0, -790.0, -850.0, -892.0)  # the came lines round the shade

# Table lamp: a walnut foot, a glazed body, a brass neck and socket, a harp and a pleated shade
T_BASE = [(0, 0, "wood"), (70, 0, "wood"), (75, 4, "wood"), (75, 13, "wood"), (67, 20, "wood"),
          (50, 22, "ceramic"), (47, 31, "ceramic"), (60, 52, "ceramic"), (80, 86, "ceramic"), (89, 120, "ceramic"),
          (84, 154, "ceramic"), (65, 188, "ceramic"), (44, 214, "ceramic"), (35, 230, "brass"),
          (31, 239, "brass"), (15, 244, "brass"), (15, 286, "brass"), (22, 291, "brass"), (22, 332, "black"), (0, 334, "")]
T_SHADE = (325.0, 545.0, 150.0, 120.0)  # z of the lower and upper rim, their radii
T_NECK = 292.0  # where the harp starts
T_PLEATS = 72

# Floor lamp
F_BASE = [(0, 0, "brass"), (150, 0, "brass"), (152, 5, "brass"), (146, 15, "brass"), (70, 27, "brass"), (30, 34, "wood"),
          (36, 44, "wood"), (34, 62, "wood"), (20, 84, "wood"), (13, 96, "brass"),
          (11, 100, "brass"), (11, 640, "wood"), (19, 646, "wood"), (25, 672, "wood"), (25, 716, "wood"), (19, 748, "wood"), (11, 756, "brass"),
          (11, 1222, "wood"), (20, 1228, "wood"), (22, 1246, "wood"), (14, 1262, "brass"),
          (14, 1296, "brass"), (22, 1302, "brass"), (22, 1396, "black"), (0, 1398, "")]
F_SHADE = (1285.0, 1550.0, 190.0, 150.0)
F_NECK = 1304.0
S_WALL = 1.5  # the fabric shades
TRIM = 10.0  # the band at each rim
FINIAL = 11.0  # over the upper rim

# Stair light: a walnut plate, a brass fitter and an opal globe; r and y
W_PLATE = [(62, 0, "wood"), (62, 9, "wood"), (57, 14, "wood"), (44, 15, "brass"), (44, 20, "brass"), (39, 24, "brass"), (39, 38, "")]
W_GLOBE = (92.0, 67.0, 34.0)  # the centre's y, the radius, the neck's radius


def globe():
    y, r, n = W_GLOBE
    a0 = math.asin(n / r)
    pts = [(r * math.sin(a0 + (math.pi - a0) * i / 8), y - r * math.cos(a0 + (math.pi - a0) * i / 8)) for i in range(8)]
    return pts + [(0, y + r)]


def openings():
    """Per shade: half-angle of the light cone through the lower and the upper opening, from the bulb."""
    out = {"Pendant": (math.degrees(math.atan(P_SHADE[0][0] / (BULB["Pendant"][2] - P_SHADE[0][1]))), 0.0)}
    for n, (z0, z1, r0, r1) in (("Table_Lamp", T_SHADE), ("Floor_Lamp", F_SHADE)):
        b = BULB[n][2]
        out[n] = (math.degrees(math.atan((r0 - S_WALL) / (b - z0))), math.degrees(math.atan((r1 - S_WALL) / (z1 - b))))
    return out


if __name__ == "__main__":
    for k, v in openings().items():
        print(k, "down %.1f up %.1f" % v)
