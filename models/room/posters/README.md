# Poster images

Drop pictures here (`.png`, `.jpg`, `.jpeg`, `.webp`) and run

    ../build_shell.sh posters

to put them on the walls of `shell.glb`. Only the poster atlas is rebuilt.

- There are ten slots: five 61 x 91 cm and four 42 x 59 cm upright, and one
  91 x 61 cm lying down, above the desk.
- Images are taken in name order. Each goes to the free slot whose shape is
  nearest its own; of equal ones, to the slot nearest to what is seen from the
  desk. So the first upright picture lands right of the desk, the first wide one
  above it.
- A picture is scaled and cropped about its middle to fill its slot.
- Slots without a picture stay blank paper, pictures past the tenth are
  left out.

`../posters.json` lists which picture went where.
