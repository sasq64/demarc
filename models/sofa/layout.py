"""Shared dimensions, in metres. Origin on the floor under the middle of the footprint, the front is -Y, Z up."""

W, D, H = 2.10, 0.90, 0.80  # the box: x +-W/2, y +-D/2, z 0..H
OVER = 0.0  # how far a cushion may stand over H

# Plinth: dark wood, set in under the body.
PLINTH_H = 0.075
PLINTH_IN = (0.05, 0.06, 0.04)  # from the sides, the front, the back
PLINTH_R = 0.008
BODY_Z = 0.07  # the upholstered body's underside

# Arms: a roll on a slab, swept from front to back. (x from the arm's middle to the outside, z), inside to outside.
ARM_W, ARM_H = 0.20, 0.62
ARM_Y = (-0.44, 0.45)
ARM_ROLL = (0.10, 0.52)  # radius and height of the roll's middle
ARM_ROLL_FROM, ARM_ROLL_STEPS = 222.0, 29  # degrees from the inside, going over the top to the mirror angle
ARM_SLAB = ((-0.078, BODY_Z), (-0.078, 0.30), (-0.076, 0.415)), ((0.076, 0.415), (0.08, 0.25), (0.08, BODY_Z))
ARM_END_R = 0.03  # roundover of the front and back panels' edges
ARM_END_STEPS = 4

# Seat deck with the front rail, and the back's frame, both between the arms.
INNER = W / 2 - ARM_W  # 0.85
RAIL = ((-0.428, 0.30), (BODY_Z, 0.305), 0.03)  # y, z, edge radius
BACK = ((0.27, 0.45), (BODY_Z, 0.70), 0.045)

# Loose cushions, three and three. Seats: x, y, z half sizes of one; backs lean.
GAP = 0.003
SEAT_Z = 0.44  # top of the seat cushions at their front edge
SEAT_T = 0.15
SEAT_Y = (-0.442, 0.225)
SEAT_R = 0.06
SEAT_CROWN, SEAT_FRONT_BULGE, SEAT_BARREL = 0.03, 0.008, 0.035
BACK_T, BACK_HEIGHT = 0.18, 0.365
BACK_R = 0.07
BACK_LEAN = 11.0  # degrees from upright
BACK_AT = (0.185, 0.609)  # y, z of a back cushion's middle
BACK_CROWN, BACK_BARREL, BACK_SLUMP = 0.03, 0.05, 0.12
JITTER = 1978  # seed: no two cushions are quite alike

# Textures. Corduroy: the wales run along V everywhere and are WALE_PX wide, so every cloth chart has DU across them.
TEX = 2048
DU = 1000.0  # pixels a metre across the wales
WALE_PX = 8  # 8 mm a wale
WALE_DEPTH = 0.0016
PIPING = 0.007
PAD = 5
WOOD_DU = 880.0
