#!/usr/bin/env python3
"""What stands in the room, or in the party's hall (`party`), and is not baked into it: python3 objects.py writes objects.json, which minimarc
embeds. Boxes are metres in the model's own axes as its .glb has them: X right, Y up, Z to the front."""

import json
import math
import os
import struct
import sys

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "room"))
import plan as P

sys.path[0] = os.path.join(HERE, "party")
del sys.modules["plan"]
import plan as PARTY

BEIGE = (0.55, 0.49, 0.38)
FRAME = (0.33, 0.295, 0.245)  # around the 1084's glass
RED = (0.21, 0.02, 0.02)
BLACK = (0.018, 0.018, 0.018)
CHARCOAL = (0.022, 0.019, 0.018)  # the 1702's surround and rear
ST_GREY = (0.49, 0.5, 0.46)
IVORY = (0.67, 0.64, 0.54)
DESK = P.scene(*P.DESK[0][:2], P.DESK_TOP[2])[1]
SCREEN = P.scene(*P.MONITOR[0])


def monitor(name, hit, blocks, scale=1.0, back=0.0):
    """Alternatives in a slot are where the scene is, so that they take each other's place. `back` is how far
    it is behind the picture, for a tube that bulges out of its frame. One whose picture is higher over its
    foot than the scene's starts that much higher."""
    origin = (*SCREEN[:2], SCREEN[2] - back)
    sized = lambda box: [[v * scale for v in corner] for corner in box]
    lift = max(0.0, DESK - SCREEN[1] - hit[0][1] * scale)
    return {"id": name, "slot": "monitor", "role": "screen", "origin": origin, "scale": scale, "hits": [sized(hit)],
            "blocks": [(*sized((a, b)), color) for a, b, color in blocks], "pivot": (0, 0, 0),
            "foot": (0, DESK - SCREEN[1] - lift, -0.15), "grab": "upright", "rests": True, "mixed": True,
            **({"start": {"at": (0, lift, 0)}} if lift > 1e-4 else {})}


def mm(color, *boxes):
    """Boxes of a model's `layout.py`, x0, x1, y0, y1, z0, z1 in mm from the middle of the picture, as `blocks`."""
    return [((x0 / 1000, z0 / 1000, -y1 / 1000), (x1 / 1000, z1 / 1000, -y0 / 1000), color)
            for x0, x1, y0, y1, z0, z1 in boxes]


def bigscreen(name, seat):
    """The party's screen, seen from `seat`, has the picture in place of a monitor: it starts as many times a
    monitor's size as its picture is wider than `SCREEN_SIZE` in scene.rs, and is not carried. The picture is a
    little in front of its frame."""
    centre, size, back = (0, DESK + 0.1745, -0.8), PARTY.SCREEN[1][0] / 0.275, 0.02
    at = PARTY.scene(*PARTY.SCREEN[0], seat)
    w, h = (v / 2 / size for v in PARTY.SCREEN[1])
    return {"id": name, "model": "bigscreen", "slot": "monitor", "role": "screen", "scale": 1 / size,
            "start": {"at": [a - size * c for a, c in zip(at, centre)], "scale": size},
            "origin": (centre[0], centre[1], centre[2] - back / size), "hits": [],
            "blocks": [((-w, -h, -0.3 / size), (w, h, -0.05 / size), BLACK)], "grab": "upright", "rests": False,
            "mixed": False, "party": True}


def keyboard(name, at, hits, blocks, zone=None, color=BEIGE, power=None, switch=None):
    origin = P.scene(*at)
    foot = (0, DESK - origin[1], -0.64 - origin[2])
    return {"id": name, "slot": "keyboard", "role": "keys", "origin": origin, "hits": hits,
            "blocks": [(*b, color) for b in blocks], "pivot": foot, "foot": foot, "grab": "upright", "rests": True,
            "mixed": True, "party": True, "zone": zone, "power": power, "switch": switch}


def books():
    """Each of the file's nodes, where it is in the room."""
    raw = open(os.path.join(HERE, "books/books.glb"), "rb").read()
    doc = json.loads(raw[20:20 + struct.unpack_from("<I", raw, 12)[0]])
    for i, node in enumerate(doc["nodes"]):
        shape = doc["accessors"][doc["meshes"][node["mesh"]]["primitives"][0]["attributes"]["POSITION"]]
        x, y, z = node["translation"]
        yield {"id": f"book{i}", "model": "books", "node": node["name"], "role": "plain",
               "start": {"at": P.scene(x, -z, y), "turn": node["rotation"]},
               "hits": [[shape["min"], shape["max"]]], "grab": "free", "rests": True, "mixed": False}


def recorder_zone():
    """The cassette in the RQ-2102's door, which it turns with: places from rq2102/README.md, as the .glb has them.
    It goes in along the open door, either side up; the door and the keys are what opens and shuts it."""
    a, hinge, shut, out = math.radians(-35), (0.0, 0.0495, 0.004), (0.0, 0.035, 0.04), 0.075
    c, s = math.cos(a), math.sin(a)
    opened = lambda y, z: (y * c - z * s, y * s + z * c)
    y, z = opened(shut[1] - hinge[1], shut[2] - hinge[2])
    inside = (0.0, hinge[1] + y, hinge[2] + z)
    y, z = opened(0.0, out)
    open_turn = (math.sin(a / 2), 0, 0, math.cos(a / 2))
    return {"takes": "cassette", "at": (0.0, inside[1] + y, inside[2] + z), "turn": open_turn, "reach": 0.06, "flip": 0.01205,
            "lock": {"at": inside, "node": "Lid", "open": open_turn, "shut": (0, 0, 0, 1), "hinge": hinge,
                     "hit": {"min": (-0.0675, 0.03, 0.004), "max": (0.0675, 0.056, 0.1255)}}}


turned = math.radians(P.BOOMBOX[1]) / 2
PHONE_AT = (-0.34, DESK + 0.0112, -0.58)  # left of the keyboard, where there are no drawers
# Models that are not in the room for now.
LEFT_OUT = ("boombox", "books")

OBJECTS = [
    {"id": "phone", "role": "ui", "start": {"at": PHONE_AT}, "drawer": 0,
     "hits": [[(-0.0394, -0.0112, -0.082), (0.0394, 0.0001, 0.082)]], "grab": "hand", "rests": True, "mixed": True,
     "party": True},
    {"id": "mouse", "role": "mouse", "start": {"at": (0.3, DESK, -0.56)},
     "hits": [[(-0.0348, 0.0, -0.0555), (0.0348, 0.0321, 0.0555)]], "foot": (0, 0, 0), "grab": "upright",
     "rests": True, "mixed": True, "party": True, "computers": ("c64", "a1200", "atarist", "modelm")},
    {"id": "tac2", "role": "joystick", "start": {"at": (0.58, DESK, -0.58)},
     "hits": [[(-0.0545, 0.0, -0.051), (0.0545, 0.0415, 0.058)], [(-0.019, 0.0415, -0.019), (0.019, 0.055, 0.019)],
              [(-0.007, 0.055, -0.007), (0.007, 0.08, 0.007)], [(-0.0175, 0.08, -0.0175), (0.0175, 0.1162, 0.0175)]],
     "foot": (0, 0, 0), "grab": "hand", "rests": True, "mixed": False, "party": True},
    # A cartridge for the C64's `zone`; what is in it is in cartridge.rs.
    {"id": "csdb", "model": "cartridge", "role": "plain", "kind": "cartridge", "label": "CSDb", "start": {"at": (0.42, DESK, -0.58)},
     "hits": [[(-0.03425, 0.0, -0.0445), (0.03425, 0.02, 0.0445)]], "grab": "hand", "rests": True, "mixed": True, "party": True,
     "computers": ("c64",)},
    {"id": "retroreplay", "model": "cartridge", "role": "plain", "kind": "cartridge", "label": "Retro Replay", "start": {"at": (0.491, DESK, -0.58)},
     "hits": [[(-0.03425, 0.0, -0.0445), (0.03425, 0.02, 0.0445)]], "grab": "hand", "rests": True, "mixed": True, "party": True,
     "computers": ("c64",)},
    # The waste bin under the desk. It is not carried; what is let go in `bin` goes to the trash.
    {"id": "trashcan", "role": "plain", "start": {"at": P.scene(*P.TRASH[0])}, "hits": [],
     "bin": [(P.TRASH[2][0], P.TRASH[2][4], -P.TRASH[2][3]), (P.TRASH[2][1], P.TRASH[2][5], -P.TRASH[2][2])],
     "grab": "upright", "rests": False, "mixed": False},
    # The notice board. It is not carried; `notes` is its cork.
    {"id": "corkboard", "role": "plain", "start": {"at": P.scene(*P.CORKBOARD[0])}, "hits": [],
     "notes": [(P.CORK[0], P.CORK[3], -P.CORK[2]), (P.CORK[1], P.CORK[4], -P.CORK[2])],
     "grab": "upright", "rests": False, "mixed": False},
    *books(),
    {"id": "boombox", "role": "plain", "start": {"at": P.scene(*P.BOOMBOX[0]), "turn": (0, math.sin(turned), 0, math.cos(turned))},
     "hits": [[(-0.24, 0.0, -0.055), (0.24, 0.156, 0.062)], [(-0.211, 0.15, -0.036), (0.211, 0.202, -0.024)]],
     "blocks": [((-0.232, 0.008, -0.048), (0.232, 0.145, 0.048), RED)], "foot": (0, 0, 0), "grab": "upright",
     "rests": True, "mixed": False},
    # Its disk goes where 1541/README.md has `Disk_Slot` and `Disk`; the box is around the lever, open and shut.
    {"id": "1541", "role": "plain", "start": {"at": P.scene(*P.DRIVE[0])},
     "hits": [[(-0.1, 0.0, -0.187), (0.1, 0.097, 0.187)]],
     "blocks": [((-0.09, 0.008, -0.175), (0.09, 0.088, 0.0), BEIGE), ((-0.09, 0.008, 0.0), (0.09, 0.088, 0.175), BEIGE)],
     "foot": (0, 0, 0), "grab": "upright", "rests": True, "mixed": False, "party": True, "computers": ("c64",),
     "zone": {"takes": "floppy525", "at": (0.00325, 0.0424, 0.255175), "turn": (0, 1, 0, 0), "reach": 0.06, "flip": 0.0016,
              "lock": {"at": (0.00325, 0.0424, 0.115825), "node": "Latch", "shut": (0, 0, -0.7071068, 0.7071068),
                       "hit": {"min": (-0.039, 0.025, 0.187), "max": (0.001, 0.064, 0.2035)}}}},
    # As the 1541, with its front where that one's is; places from atari1050/README.md.
    {"id": "atari1050", "role": "plain", "start": {"at": P.scene(P.DRIVE[0][0], P.DRIVE[0][1] - 0.0346, P.DRIVE[0][2])},
     "hits": [[(-0.094, 0.0, -0.1524), (0.094, 0.0889, 0.1524)]],
     "blocks": [((-0.085, 0.008, -0.14), (0.085, 0.08, 0.0), BEIGE), ((-0.085, 0.008, 0.0), (0.085, 0.08, 0.14), BEIGE)],
     "foot": (0, 0, 0), "grab": "upright", "rests": True, "mixed": False, "party": True, "computers": ("atari800xl",),
     "zone": {"takes": "floppy525", "at": (0.0, 0.0566, 0.213075), "turn": (0, 1, 0, 0), "reach": 0.06, "flip": 0.0016,
              "lock": {"at": (0.0, 0.0566, 0.077725), "node": "Latch", "shut": (0, 0, -0.7071068, 0.7071068),
                       "hit": {"min": (-0.044, 0.035, 0.1524), "max": (-0.004, 0.075, 0.161)}}}},
    # The same, with the A1200, as its DF1: ("unit"); places from a1010/README.md, the box is around the eject button.
    {"id": "a1010", "role": "plain", "start": {"at": P.scene(P.DRIVE[0][0], P.DRIVE[0][1] - 0.0854, P.DRIVE[0][2])},
     "hits": [[(-0.0777, 0.0, -0.1266), (0.0777, 0.06985, 0.1051)]],
     "blocks": [((-0.0697, 0.009, -0.0936), (0.0697, 0.0366, 0.0846), BEIGE), ((-0.0697, 0.0366, -0.0936), (0.0697, 0.06185, -0.0224), BEIGE)],
     "foot": (0, 0, 0), "grab": "upright", "rests": True, "mixed": False, "party": True, "computers": ("a1200",),
     "zone": {"takes": "floppy35", "unit": 1, "at": (0.0, 0.04515, 0.1406), "turn": (0, 0, 0, 1), "reach": 0.06, "flip": 0.0033,
              "lock": {"at": (0.0, 0.04515, 0.0391), "node": "Button_Eject", "shut": (0, 0, 0, 1),
                       "hit": {"min": (0.0288, 0.02835, 0.1016), "max": (0.0493, 0.03835, 0.1071)}}}},
    # Where the drives are, with its keys where their fronts are.
    {"id": "rq2102", "role": "plain", "start": {"at": P.scene(P.DRIVE[0][0], P.DRIVE[0][1] - 0.0525, P.DRIVE[0][2])},
     "hits": [[(-0.07, 0.0, -0.1255), (0.07, 0.052, 0.1345)]],
     "blocks": [((-0.062, 0.008, -0.115), (0.062, 0.044, 0.0), BLACK), ((-0.018, 0.008, 0.0), (0.062, 0.022, 0.095), BLACK)],
     "foot": (0, 0, 0), "grab": "upright", "rests": True, "mixed": False, "party": True, "computers": ("spectrum",),
     "zone": recorder_zone()},
    # The monitor stands on its `top`. Its own drive, from ps2_55sx/README.md; the box is around the eject button.
    {"id": "ps2_55sx", "role": "plain", "start": {"at": P.scene(*P.PS2[0])},
     "hits": [[(-0.203, 0.0, -0.1985), (0.203, 0.102, 0.1985)]],
     "blocks": [((-0.193, 0.012, -0.18), (0.193, 0.092, 0.0), IVORY), ((-0.193, 0.012, 0.0), (0.193, 0.092, 0.185), IVORY)],
     "foot": (0, 0, 0), "grab": "upright", "rests": True, "mixed": True, "party": True, "computers": ("modelm",),
     "top": [(-0.1985, 0.102, -0.1985), (0.1985, 0.102, 0.1985)],
     "zone": {"takes": "floppy35", "at": (-0.02075, 0.07625, 0.2375), "turn": (0, 0, 0, 1), "reach": 0.06, "flip": 0.0033,
              "lock": {"at": (-0.02075, 0.07625, 0.1435), "node": "Button_Eject", "shut": (0, 0, 0, 1),
                       "hit": {"min": (-0.007, 0.054, 0.19), "max": (0.026, 0.084, 0.212)}}},
     "power": [(-0.007, 0.054, 0.19), (0.026, 0.084, 0.212)]},
    keyboard("c64", P.C64[0],
             [[(-0.204, -0.0017, -0.12), (0.204, 0.053, 0.001)], [(-0.204, -0.0017, -0.205), (0.204, 0.077, -0.12)]],
             [((-0.19, 0.005, -0.06), (0.19, 0.041, -0.012)),
              ((-0.19, 0.005, -0.122), (0.19, 0.046, -0.06)),
              ((-0.19, 0.005, -0.19), (0.19, 0.063, -0.122))],
             # The expansion port, c64/layout.py's `CART`. The monitor is right behind it, so a cartridge goes in from over
             # the case, and most of it is in there. The box, to take it out by, is over the rear of the case too.
             {"takes": "cartridge", "at": (0.12225, 0.085, -0.195), "turn": (0, 0, 0, 1), "reach": 0.12,
              "lock": {"at": (0.12225, 0.0061, -0.1905), "node": None, "shut": (0, 0, 0, 1),
                       "hit": {"min": (0.082, 0.0, -0.245), "max": (0.163, 0.085, -0.14)}}},
             # The rocker switch in the right side, c64/layout.py's `SWITCH_Y`, and what is over it, as the hand comes from there.
             power=[(0.19, 0.0, -0.17), (0.236, 0.06, -0.132)]),
    keyboard("a1200", P.A1200[0],
             [[(-0.2455, 0.0, -0.06), (0.2475, 0.031, 0.001)], [(-0.2455, 0.0, -0.12), (0.2475, 0.049, -0.06)],
              [(-0.2455, 0.0, -0.15), (0.2475, 0.058, -0.12)], [(-0.2455, 0.0, -0.2445), (0.2475, 0.073, -0.15)]],
             [((-0.225, 0.008, -0.04), (0.225, 0.012, -0.012)),
              ((-0.225, 0.008, -0.08), (0.225, 0.013, -0.04)),
              ((-0.225, 0.008, -0.12), (0.225, 0.023, -0.08)),
              ((-0.225, 0.008, -0.15), (0.225, 0.034, -0.12)),
              ((-0.225, 0.008, -0.18), (0.225, 0.044, -0.15)),
              ((-0.225, 0.008, -0.22), (0.225, 0.052, -0.18))],
             # Its own drive, from a1200/layout.py's `SLOT` and `BUTTON`: the disk lies as the deck slopes, the
             # shutter first, and the box is around the eject button and out of the corner of the deck over it.
             {"takes": "floppy35", "at": (0.3, 0.0371, -0.185), "turn": (0.1008487, 0.6998782, 0.1008487, 0.6998782),
              "reach": 0.06, "flip": 0.0033,
              "lock": {"at": (0.196, 0.0371, -0.185), "node": "Button_Eject", "shut": (0, 0, 0, 1),
                       "hit": {"min": (0.185, 0.02, -0.25), "max": (0.256, 0.085, -0.16)}}},
             power=[(0.185, 0.02, -0.25), (0.256, 0.085, -0.16)]),
    # The faceplate with its keys, and the raised part behind it.
    keyboard("spectrum", P.SPECTRUM[0],
             [[(-0.1165, 0.0, -0.1), (0.1165, 0.021, 0.0)], [(-0.1165, 0.0, -0.144), (0.1165, 0.03, -0.1)]],
             [((-0.11, 0.004, -0.1), (0.11, 0.01, -0.005)), ((-0.11, 0.004, -0.134), (0.11, 0.027, -0.107))],
             # It has no switch: its power socket at the rear.
             color=BLACK, power=[(0.083, 0.0, -0.158), (0.112, 0.036, -0.128)]),
    # The slope with its keys, the lower console keys beside them, and the flat top behind.
    keyboard("atari800xl", P.ATARI800XL[0],
             [[(-0.1875, 0.0, -0.07), (0.143, 0.055, 0.0)], [(-0.1875, 0.0, -0.125), (0.143, 0.064, -0.07)],
              *([(0.143, 0.0, -y1), (0.1875, top, -y0)] for y0, y1, top in
                ((0.0, 0.05, 0.043), (0.05, 0.07, 0.047), (0.07, 0.089, 0.051), (0.089, 0.107, 0.055), (0.107, 0.125, 0.059))),
              [(-0.1875, 0.0, -0.2181), (0.1875, 0.064, -0.125)]],
             [((-0.175, 0.008, -0.06), (0.175, 0.028, -0.012)), ((-0.175, 0.008, -0.125), (0.175, 0.04, -0.06)),
              ((-0.175, 0.008, -0.205), (0.175, 0.055, -0.125))],
             # The switch in the rear, and the edge of the case over it.
             power=[(-0.18, 0.0, -0.235), (-0.14, 0.072, -0.185)],
             # By `ROCKER_TURN` in atari800xl/layout.py.
             switch={"node": "Power_Switch", "on": (0.1422896, 0, 0, 0.9898252)}),
    # The keys in three steps, the function keys' ledge, and the box behind. Its own drive, from atarist/README.md:
    # the disk lies flat, its underside at 37.45 mm, and goes in from the right; the box is around the eject button.
    keyboard("atarist", P.ATARIST[0],
             [[(-0.235, 0.0, -0.04), (0.235, 0.0443, 0.0)], [(-0.235, 0.0, -0.08), (0.235, 0.0517, -0.04)],
              [(-0.235, 0.0, -0.121), (0.235, 0.0569, -0.08)], [(-0.235, 0.0, -0.16), (0.235, 0.0605, -0.121)],
              [(-0.235, 0.0, -0.2921), (0.237, 0.0605, -0.16)]],
             [((-0.225, 0.008, -0.08), (0.225, 0.0138, -0.04)), ((-0.225, 0.008, -0.118), (0.225, 0.0214, -0.08)),
              ((-0.225, 0.008, -0.156), (0.225, 0.037, -0.124)), ((-0.205, 0.008, -0.275), (0.13, 0.052, -0.166)),
              ((0.13, 0.008, -0.275), (0.222, 0.031, -0.166))],
             {"takes": "floppy35", "at": (0.289, 0.03745, -0.21825), "turn": (0, 0.7071068, 0, 0.7071068),
              "reach": 0.06, "flip": 0.0033,
              "lock": {"at": (0.185, 0.03745, -0.21825), "node": "Button_Eject", "shut": (0, 0, 0, 1),
                       "hit": {"min": (0.22, 0.015, -0.275), "max": (0.25, 0.04, -0.23)}}},
             color=ST_GREY, power=[(0.22, 0.015, -0.275), (0.25, 0.04, -0.23)]),
    # A step for each row of keys, the rim behind with the locks' lights, and the cable.
    keyboard("modelm", P.MODELM[0],
             [*([(-0.2435, 0.0, -z1), (0.2435, top, -z0)] for z0, z1, top in
                ((0.0, 0.045, 0.0275), (0.045, 0.063, 0.0295), (0.063, 0.082, 0.032), (0.082, 0.101, 0.0352),
                 (0.101, 0.13, 0.039), (0.13, 0.207, 0.0482))),
              [(-0.114, 0.01, -0.245), (-0.098, 0.03, -0.207)]],
             [((-0.232, 0.003, -z1), (0.232, top, -z0)) for z0, z1, top in
              ((0.012, 0.05, 0.007), (0.05, 0.09, 0.009), (0.09, 0.125, 0.015), (0.125, 0.165, 0.022), (0.165, 0.198, 0.036))],
             color=IVORY),
    # The neck, the back above the sockets and below, the body, the front
    monitor("1084", [(-0.178, -0.1745, -0.3743), (0.178, 0.1435, 0.0249)],
            [((-0.07, -0.085, -0.368), (0.07, 0.018, -0.316), BEIGE),
             ((-0.155, -0.105, -0.316), (0.155, 0.055, -0.236), BEIGE),
             ((-0.155, -0.155, -0.29), (0.155, -0.105, -0.236), BEIGE),
             ((-0.162, -0.155, -0.236), (0.162, 0.085, -0.145), BEIGE),
             ((-0.168, -0.155, -0.145), (0.168, 0.13, -0.005), BEIGE),
             ((-0.17, -0.112, -0.005), (-0.148, 0.114, 0.018), FRAME),
             ((0.148, -0.112, -0.005), (0.17, 0.114, 0.018), FRAME),
             ((-0.17, 0.114, -0.005), (0.17, 0.13, 0.018), FRAME),
             ((-0.17, -0.148, -0.005), (0.17, -0.112, 0.02), BEIGE)], back=0.004),
    # The back, the body and its foot, the front
    monitor("cm14", [(-0.1785, -0.1735, -0.3602), (0.1785, 0.1295, 0.0369)],
            [((-0.115, -0.112, -0.35), (0.115, 0.083, -0.25), BEIGE),
             ((-0.128, -0.118, -0.25), (0.128, 0.091, -0.188), BEIGE),
             ((-0.163, -0.14, -0.188), (0.163, 0.117, -0.022), BEIGE),
             ((-0.08, -0.172, -0.2), (0.08, -0.14, -0.05), BEIGE),
             ((-0.174, -0.147, -0.022), (-0.154, 0.125, 0.022), BEIGE),
             ((0.154, -0.147, -0.022), (0.174, 0.125, 0.022), BEIGE),
             ((-0.154, 0.117, -0.022), (0.154, 0.125, 0.022), BEIGE),
             ((-0.154, -0.147, -0.022), (0.154, -0.117, 0.022), BEIGE)]),
    # The back, the body, the front. Its screen is larger than the others'.
    monitor("tv", [(-0.2355, -0.2205, -0.3782), (0.2355, 0.179, 0.034)],
            [((-0.135, -0.195, -0.36), (0.135, 0.095, -0.27), BLACK),
             ((-0.155, -0.2, -0.27), (0.155, 0.11, -0.19), BLACK),
             ((-0.205, -0.207, -0.19), (0.205, 0.15, -0.03), BLACK),
             ((-0.23, -0.211, -0.03), (-0.188, 0.173, 0.022), BLACK),
             ((0.188, -0.211, -0.03), (0.23, 0.173, 0.022), BLACK),
             ((-0.188, 0.142, -0.03), (0.188, 0.173, 0.022), BLACK),
             ((-0.188, -0.211, -0.03), (0.188, -0.142, 0.022), BLACK)], 0.79),
    # The sleeve, the door and the band over it; the dark surround; the rear cover and its neck
    monitor("1702", [(-0.19, -0.203, -0.3623), (0.19, 0.159, 0.026)],
            mm(BEIGE, (-181, 181, 6, 160, -194, 143), (-185, 185, -14, 6, -196, -160), (-185, 185, -6, 6, -137, -112))
            + mm(CHARCOAL, (-185, 185, -20, 6, 112, 143), (-185, -172, -20, 6, -112, 112),
                 (172, 185, -20, 6, -112, 112), (-175, 175, 160, 228, -178, 105), (-150, 150, 228, 280, -130, 40),
                 (-85, 85, 280, 356, -82, 72)), back=0.004),
    # The hood around the tube, the tapering body, the base
    monitor("sc1224", [(-0.1635, -0.15, -0.3358), (0.1635, 0.133, 0.0207)],
            mm(ST_GREY, (-158, 158, -15, 96, 94, 128), (-158, 158, -15, 96, -127, -94),
               (-158, -125, -15, 96, -94, 94), (125, 158, -15, 96, -94, 94), (-119, 119, 5, 96, -94, 94),
               (-138, 138, 96, 225, -92, 84), (-124, 124, 225, 330, -92, 66), (-116, 116, 30, 296, -144, -92)),
            0.275 / 0.226, 0.004),
    # The front section and its frame, the back housing, the stand and its turret
    monitor("1950", [(-0.185, -0.21, -0.375), (0.185, 0.15, 0.0164)],
            mm(IVORY, (-180, 180, 3, 117, -157, 145), (-180, 180, -11, 3, 126, 145), (-180, 180, -11, 3, -157, -126),
               (-180, -161, -11, 3, -126, 126), (161, 180, -11, 3, -126, 126), (-163, 163, 117, 364, -150, 68),
               (-141, 141, -11, 299, -206, -195), (-45, 45, 96, 186, -195, -157)), 0.275 / 0.266, 0.004),
    bigscreen("bigscreen", PARTY.SEAT),
    bigscreen("bigscreen_floor", PARTY.FLOOR_SEAT),
]


def rounded(v):
    if isinstance(v, float):
        return round(v, 7)
    if isinstance(v, dict):
        return {k: rounded(w) for k, w in v.items()}
    return [rounded(w) for w in v] if isinstance(v, (list, tuple)) else v


def finished(o):
    """With all points from where the object's pose is."""
    origin = o.get("origin", (0, 0, 0))
    move = lambda p: [a + b for a, b in zip(p, origin)]
    box = lambda b: {"min": move(b[0]), "max": move(b[1])}
    out = {"model": o["id"], "node": None, "slot": None, "scale": 1.0, "zone": None, "label": None, "party": False, "computers": None, "top": None, "power": None, "switch": None, "bin": None, "notes": None, "drawer": None, **o, "origin": origin}
    out["start"] = {"at": (0, 0, 0), "turn": (0, 0, 0, 1), "scale": 1.0, **o.get("start", {})}
    out["hits"] = [box(b) for b in o["hits"]]
    out["blocks"] = [{**box(b), "color": b[2], "cell": 0.025} for b in o.get("blocks", ())]
    if o.get("top"):
        out["top"] = box(o["top"])
    if o.get("power"):
        out["power"] = box(o["power"])
    if o.get("bin"):
        out["bin"] = box(o["bin"])
    if o.get("notes"):
        out["notes"] = box(o["notes"])
    if zone := o.get("zone"):
        lock = zone["lock"] and {**zone["lock"], "at": move(zone["lock"]["at"]),
                                 "hit": {k: move(v) for k, v in zone["lock"]["hit"].items()},
                                 **({"hinge": move(zone["lock"]["hinge"])} if "hinge" in zone["lock"] else {})}
        out["zone"] = {**zone, "at": move(zone["at"]), "lock": lock}
    out["pivot"] = move(o.get("pivot", (0, 0, 0)))
    out["foot"] = move(o["foot"]) if "foot" in o else None
    return out


if __name__ == "__main__":
    there = [o for o in OBJECTS if o.get("model", o["id"]) not in LEFT_OUT]
    with open(os.path.join(HERE, "objects.json"), "w") as f:
        lines = ",\n".join(json.dumps(rounded(finished(o))) for o in there)
        f.write(f"[\n{lines}\n]\n")
    print(len(there), "objects")
