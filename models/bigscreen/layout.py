"""The big screen's sizes, in metres. Its origin is the middle of the picture, which faces -Y (Blender axes)."""

PICTURE = (12.0, 9.0)  # width and height: 4:3, as minimarc's picture
BORDER = 0.25  # the black edge around the picture
DEPTH = 0.10  # of the frame behind the picture's plane
TRUSS = 0.40  # the box truss it hangs in, chord to chord
POST = PICTURE[0] / 2 + BORDER + 0.15 + TRUSS / 2  # |x| of each upright's middle
BEAM = PICTURE[1] / 2 + BORDER + 0.3 + TRUSS / 2  # z of the middle of the truss on top
FLOOR = -6.3  # z of the stage that the uprights stand on
TRUSS_Y = 0.30  # the truss stands this far behind the picture
PLATE = (0.9, 0.9, 0.03)  # under each upright

# The texture's four quarters: left, top, right, bottom from 0 to 1.
SWATCHES = {"alu": (0.0, 0.0, 0.5, 0.5), "black": (0.5, 0.0, 1.0, 0.5), "steel": (0.0, 0.5, 0.5, 1.0), "strap": (0.5, 0.5, 1.0, 1.0)}
