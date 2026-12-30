# Atari SC1224 for realtime VR

The 12" RGB colour monitor of the Atari ST, in the GoldStar case (chassis CA-3,
"Made in Korea", 220 V): the one with three thumbwheels on the right side
behind the hood, a slot grille on both sides, a green LED and the badge on the
front, standing on a narrower base. Not in minimarc yet; it is made to take the
place of the `1084`, with the same nodes and origin.

- `sc1224.glb`: PNG textures.
- `sc1224.blend`: source scene, textures in `textures/`.

| | |
|---|---|
| Triangles | 3,660 |
| Nodes | `Atari_SC1224` (empty) with `Monitor`, `Screen` and `Glass` |
| Materials | `SC1224`, `SC1224_Led` (emissive green), and untextured `Screen` and `Glass` |
| Textures | 4096 base color, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 327 x 283 x 356 mm |

The origin is the middle of the picture, 226 x 169.5 mm with corners of 10 mm,
150 mm above the table and 20 mm behind the front face. `Glass` is a flat pane
4 mm in front of `Screen` and 3 mm larger on each side, which fills the gasket
around the tube. The front face rolls into the opening with a radius of 4 mm
and a sloped wall 14 mm deep. minimarc leaves both out
and draws its own picture and glass there.

## Variants

The SC1224 came in at least four cases. This is the only one modelled, and only
photos of it were used:

- GoldStar, chassis CA-3 (service manual "Chassis No.: CA-3"): wheels on the
  right side, power cord and signal cable fixed. This one.
- JVC, the first version and "Version 2" (field service manual C070433, Feb.
  1986): power switch and two wheels under the front edge, on a foot.
- Samsung (field service manual C030709, Oct. 1987): three knobs and a power
  button in a strip below the tube.

## Differences from the real one

- The hood is upright. The real one leans back 4.1 degrees, which lifts its front
  edge and makes the published height of 290 mm; `render.py` adds that for its
  photo views. Upright it is 283 mm high.
- The case is 355.5 mm deep, as the side photo shows it against the height.
  The manual says 367 mm, perhaps with the cord holder.
- The picture is 4:3 and fills the tube's opening (238 x 177 mm) but for the
  gasket and 3 mm of glass; the manuals recommend 216 x 160 mm.
- The slots are painted, with normals, not holes. The wheels do not turn.
- No mains cord and no signal cable, only its grommet. The mains inlet is as on
  the photographed unit; others have a fixed cord.
- The serial number is made up. The underside is plain.

## Rebuilding

    ./build.sh                      # sc1224.blend and sc1224.glb, 4 minutes
    blender -b --python-exit-code 1 -P verify.py
    blender -b -P render.py -- out.png user [on picture.png] [clay] [lean] [s=0.5]

Dimensions are in `layout.py`, colors and lettering in `make_textures.py`.

## Specifications

From the CA-3 service manual: 12" tube, 90 degrees deflection, in-line gun,
neck 29.1 mm; analog RGB with TTL sync on a 13 pin plug; 15.75 kHz and 60 Hz;
220 V 50 Hz 0.4 A; controls On/Volume, Contrast and Brightness at the side and
V-Lin, V-Size, V-Hold, H-Position and H-Hold at the back; 327 x 367 x 290 mm
(width, depth, height); 10.7 kg. Dot pitch 0.38 mm and a recommended display
area of 216 x 160 mm are from the Samsung and JVC manuals.

## References

Not included. Sizes were measured from the front, side and rear photos of one
unit on oldcrap.org ("Atari SC1224", December 2019), which also has close-ups
of the badge and the rating plate; the shape was checked against photos on
atarimuseum.de (`sc1224_back.JPG`), a rear photo from an Atari forum, and eBay listings
of a unit whose label reads "GOLD STAR CO., LTD. CHASSIS NO.: CA-3". The
manuals are on archive.org: `SC1224_Service_Manual_CA-3`,
`sc-1224-version-2-service-manual` and
`sc-1224-color-monitor-field-service-manual-c-030709-oct-1987`.

`photo_cameras.json` holds the solved cameras: `F` and `F2` (front), `S`
(right side) and `B` (rear) are fitted to the silhouettes of the oldcrap.org
photos, `Q` to points picked on an eBay three-quarter photo. `B` draws the back
wall 3 mm too high; what is on that wall was placed by its distances within
the wall.
