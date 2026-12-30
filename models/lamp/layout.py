"""Shared dimensions, in mm and degrees.

The Base node is turned about Z by SWIVEL; in its frame the arms move in the
X-Z plane (X is the reach, Y the hinge axis). An arm's rods run along its own
+Z, the shade opens along its own -Z."""

import math

SWIVEL = -45.0
# Rest pose: the turn about Y, in the Base frame, of Arm_Lower, Arm_Upper, Shade.
LEAN, UPPER, TILT = -15.0, 76.0, -16.0
ARM = 360.0  # pivot to pivot, both arms; a Luxo L-1 at 0.8
PIVOT_Z = 80.0
GAP = 12.0  # rod centre from the arm's centre line
ROD = 9.0
PLATE = (5.0, 7.0)  # bracket plates: inner and outer |y|
END_BASE, END_ELBOW, START_UPPER, END_SHADE = 14.0, 20.0, 30.0, 24.0  # rod pivots from the node origins
SPRING_PIN = 150.0  # where a spring holds its rod, from the arm's origin
SPRING_R, SPRING_Y, SPRING_PITCH = 5.2, 13.0, 2.8
BASE_TAB = (28.0, 4.0)  # lower spring anchor, from the base pivot, Base frame
ELBOW_TAB = (-26.0, 6.0)  # upper spring anchor, Arm_Upper frame

BASE_R = 95.0
BASE = [(0, 0), (91, 0), (95, 3), (95, 13), (93, 18.5), (88, 21.5), (30, 28.5), (21, 30),
        (18, 33), (17, 51), (0, 52)]  # r, z

SH_OFF = 53.0  # shade axis from its pivot, along +X
SH_TOP = 34.0  # the cap's top above the pivot
SH_LEN = 143.0
SH_RIM = 76.5
SLOTS, SLOT_DEG, SLOT_T = 20, 4.8, (39.0, 62.0)
BULB_T, BULB_R = 95.0, 30.0  # the bulb's centre below the cap's top
CABLE_R = 2.7


def neck_r(t):
    return 27 + (t - 5) * 3.5 / 65


def rot(a, x, z):
    c, s = math.cos(math.radians(a)), math.sin(math.radians(a))
    return x * c + z * s, -x * s + z * c


def frames():
    """Origin (x, z) and turn of each node, in the Base frame."""
    p = (0.0, PIVOT_Z)
    d = rot(LEAN, 0, ARM)
    e = (p[0] + d[0], p[1] + d[1])
    d = rot(UPPER, 0, ARM)
    s = (e[0] + d[0], e[1] + d[1])
    return {"Arm_Lower": (p, LEAN), "Arm_Upper": (e, UPPER), "Shade": (s, TILT)}


def to_base(name, x, z):
    o, a = frames()[name]
    d = rot(a, x, z)
    return o[0] + d[0], o[1] + d[1]


def from_base(name, x, z):
    o, a = frames()[name]
    return rot(-a, x - o[0], z - o[1])


def to_lamp(x, y, z):
    c, s = math.cos(math.radians(SWIVEL)), math.sin(math.radians(SWIVEL))
    return x * c - y * s, x * s + y * c, z


def from_lamp(x, y, z):
    c, s = math.cos(math.radians(SWIVEL)), math.sin(math.radians(SWIVEL))
    return x * c + y * s, -x * s + y * c, z


def light():
    """Bulb centre, shade axis, where the axis meets the desk, and the
    opening's half-angle seen from the bulb's centre; Lamp frame, mm."""
    bx, bz = to_base("Shade", SH_OFF, SH_TOP - BULB_T)
    ax, az = rot(TILT, 0, -1)
    k = -bz / az
    half = math.degrees(math.atan(SH_RIM / (SH_LEN - BULB_T)))
    return to_lamp(bx, 0, bz), to_lamp(ax, 0, az), to_lamp(bx + k * ax, 0, 0), half


if __name__ == "__main__":
    for k, v in frames().items():
        print(k, [round(c, 1) for c in v[0]], v[1])
    for v in light():
        print([round(c, 3) for c in v] if isinstance(v, tuple) else round(v, 1))
