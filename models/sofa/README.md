# Corduroy sofa for the rec room

A three-seat sofa from around 1980, upholstered all over in mustard wide-wale
corduroy: rolled arms, three loose seat cushions and three loose back cushions
with piped seams, on a dark walnut plinth set in under the body. No leather.

- `sofa.glb`: the model with PNG textures.
- `sofa.blend`: the same scene, textures linked from `textures/`.

| | |
|---|---|
| Triangles | 6,676 |
| Meshes / materials | 1 / 1 opaque, `Sofa` |
| Textures | 2048 base colour, 2048 normal, 2048 occlusion-roughness-metallic |
| Units | metres, real size: 2.10 x 0.89 x 0.80 |

One node `Sofa`, origin on the floor under the middle of the 2.10 x 0.90
footprint. The front, where one sits down, is -Y in Blender (+Z in the `.glb`).

| | |
|---|---|
| Seat, top of the cushions at the front edge | 0.446 (0.472 at a cushion's crown) |
| Seat depth, front edge to the back cushions | about 0.53 |
| Arms | 0.62 high, 0.20 wide, a roll of 0.10 radius on a 0.16 slab |
| Back | frame to 0.70, cushions to 0.80, leaning 11° |
| Seat cushions | 0.564 x 0.667 x 0.15, edges rounded by 0.06 |
| Back cushions | 0.564 wide, 0.365 high, 0.18 thick (0.21 with the crown) |
| Plinth | 2.00 x 0.80 x 0.075, set in 0.05 at the sides, 0.06 in front, 0.04 behind |

Sizes are in `layout.py`. No two cushions are alike: `JITTER` seeds their
crown, lean and turn.

## Cloth

The wales are relief in the normal map, 8 mm apart and 1.6 mm deep, and run
top to bottom on the backs, the front rail and the arms' panels, front to back
on the seats, and over the arms' rolls from inside to outside. Every cloth
chart lies in the atlas with its wales along V and 1000 pixels a metre across
them (`DU`), so one stripe pattern covers all of it and charts can be squeezed
along the wales (`dv` of each `chart()` in `build_sofa.py`, shrunk by `pack()`
until all fit). The piping is painted from the lines each part gives
(`Chart.pipes`). Occlusion is baked with a floor under it.

What is never seen is left out: the cushions' undersides, the seat cushions'
back ends and the plinth's top and bottom.

## Build

    ./build.sh                 # two minutes; AO_SAMPLES=32 for a quick one
    blender -b --python-exit-code 1 -P verify.py
    blender -b -t 5 -P render.py -- out.png q3          # also front side top near back low
    blender -b -t 5 -P render.py -- out.png q3 grey     # shapes only; nonormal, day, eevee, w=960

`render.py` lights it with 2700 K lamps; `day` with white ones, to judge the
cloth's own colour (about sRGB #b8862f).

## References

Not modelled on one maker's sofa. The look is the mood picture `recroom/rec3.jpeg`.
For the build of such a sofa (rolled arms with a piped front panel, loose box
cushions, which way the wales run on each part):

- "Selling this sofa. Olive, corduroy." by sensoredmedia on Flickr (CC BY-NC-SA), photo 9202313913
- "Sofa" (a close-up of wide wales) by gingerbeardman on Flickr (CC BY-NC-ND), photo 110519158

Both were found through Openverse.

No true side photo of a sofa of this kind was found (Bing's image search
returned unrelated pictures and DuckDuckGo a challenge), so the side outline
(arm 0.62, frame 0.70, lean of the back cushions, depth of the seat) is from
the brief's sizes and the three-quarter photo, not measured.
