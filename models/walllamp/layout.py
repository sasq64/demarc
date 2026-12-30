"""Shared dimensions, in mm and degrees, in the WallLamp frame: the origin is
the middle of the wall plate's back, the wall is at -Y, Z is up."""

import math

PLATE = [(42, 0), (42, 9), (39, 14), (15, 19), (0, 19)]  # r, y
ARM_R = 6.0
PIVOT_Y = 30.0  # the arm swings about a vertical barrel here
BARREL = (9.5, 13.0)  # radius, half height
ARM_Z = 30.0
STAY_R = 4.0
STAY_AT = 150.0  # where the stay meets the arm, in y
JOINT = (0.0, 373.6, ARM_Z)  # the knuckle, its axis along X
KNUCKLE = (11.0, 9.0)  # radius, half width
TILT = 15.0  # the shade's axis from straight down, towards +Y
NECK = 22.0  # knuckle to the cap's top, along the axis
SH_LEN = 135.0
SH_RIM = 85.0
SH_CAP = (24.0, 29.0, 5.0)  # the cap's flat radius, the shoulder's radius and depth
SH_WALL = 1.2
VENTS, VENT_T, VENT_R = 10, 17.0, 3.2
BULB_T, BULB_R = 80.0, 30.0  # the bulb's centre below the cap's top
CORD_R = 2.8
CORD_Y = 3.2
SWITCH = (-12.0, 12.0, 0.3, 14.0, -232.0, -170.0)
ROCKER = (-7.0, 7.0, 14.0, 16.5, -213.0, -189.0)
CORD_END = -249.0


def axis():
    t = math.radians(TILT)
    return 0.0, math.sin(t), -math.cos(t)


def on_axis(t):
    """The point t mm below the cap's top."""
    a = axis()
    return tuple(JOINT[i] + a[i] * (NECK + t) for i in range(3))


def light():
    """Bulb centre, shade axis and the opening's half-angle seen from the bulb's centre."""
    return on_axis(BULB_T), axis(), math.degrees(math.atan(SH_RIM / (SH_LEN - BULB_T)))


if __name__ == "__main__":
    for v in light():
        print([round(c, 4) for c in v] if isinstance(v, tuple) else round(v, 1))
