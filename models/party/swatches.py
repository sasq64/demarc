"""Where each surface is in the two atlases, in cells of an eighth: column, row from the top, width, height."""

GEAR = {
    "table_white": (0, 0, 1, 1), "table_grey": (1, 0, 1, 1), "table_wood": (2, 0, 1, 1), "table_birch": (3, 0, 1, 1),
    "chair_black": (4, 0, 1, 1), "chair_blue": (5, 0, 1, 1), "chair_red": (6, 0, 1, 1), "chair_legs": (7, 0, 1, 1),
    "case_beige": (0, 1, 1, 1), "case_black": (1, 1, 1, 1), "case_grey": (2, 1, 1, 1), "case_white": (3, 1, 1, 1),
    "tower_beige": (4, 1, 1, 1), "tower_black": (5, 1, 1, 1), "tower_grey": (6, 1, 1, 1), "tower_glass": (7, 1, 1, 1),
    "keys_beige": (0, 2, 2, 1), "keys_black": (2, 2, 2, 1), "deck_black": (4, 2, 1, 1), "deck_silver": (5, 2, 1, 1),
    "crt_back": (6, 2, 1, 1), "bezel_black": (7, 2, 1, 1),
    "steel": (0, 3, 2, 1), "alu": (2, 3, 1, 1), "plywood": (3, 3, 2, 1), "molton": (5, 3, 2, 1), "ramp": (7, 3, 1, 1),
    "grille": (0, 4, 2, 1), "flightcase": (2, 4, 2, 1), "mixer": (4, 4, 2, 1), "door": (6, 4, 1, 2), "window": (7, 4, 1, 2),
    "banner_wide": (0, 5, 3, 1), "banner_orga": (3, 5, 3, 1),
    "banner_round": (0, 6, 2, 2), "banner_tall_a": (2, 6, 1, 2), "banner_tall_b": (3, 6, 1, 2), "banner_compo": (4, 6, 2, 2),
    "c64": (6, 6, 2, 1), "lamp": (6, 7, 1, 1), "can": (7, 7, 1, 1),
}

# The tower's own texture, for what is nearest the eyes: the seat's table from above, and the deck. In 0 to 1.
DESK = {"top": (0.0, 0.0, 1.0, 0.5), "deck": (0.0, 0.5, 1.0, 1.0)}

# What glows. The first rows are what the screens show.
PICTURES = 48
GLOW = {
    **{f"picture_{i}": (i % 8, i // 8, 1, 1) for i in range(PICTURES)},
    "off": (0, 6, 1, 1), "exit": (1, 6, 2, 1), "white": (3, 6, 1, 1), "rainbow": (4, 6, 2, 1), "warm": (6, 6, 1, 1),
    "lens": (7, 6, 1, 1),
    "red": (0, 7, 1, 1), "green": (1, 7, 1, 1), "blue": (2, 7, 1, 1), "teal": (3, 7, 1, 1), "magenta": (4, 7, 1, 1),
    "amber": (5, 7, 1, 1), "violet": (6, 7, 1, 1), "dim": (7, 7, 1, 1),
}
# The pictures by kind, for choosing what a machine shows.
RETRO = tuple(range(0, 16))
MODERN = tuple(range(16, 40))
DEMOS = tuple(range(40, 48))


def rect(table, name, inset=0.0):
    """Left, top, right, bottom from 0 to 1, v down as in a picture."""
    if table is DESK:
        l, t, r, b = table[name]
        return l + inset, t + inset, r - inset, b - inset
    c, r, w, h = table[name]
    return (c / 8 + inset, r / 8 + inset, (c + w) / 8 - inset, (r + h) / 8 - inset)
