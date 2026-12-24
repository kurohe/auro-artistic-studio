Sue's icons: one set, drawn as path data and rasterized for the pixels
they land on.

Every picture on a button anywhere in Sue is an [`Icon`], drawn by
[`paint`] (or [`paint_styled`] for the solid twin of an on and off
pair) in the one color the caller passes. Icons carry no color of
their own.

# The legal rule

Every icon is drawn from scratch, on the grid below, from a written
description of what it means. That description is the doc comment of
its line in the table at the end of this file. No icon is traced
from, copied from, drawn while looking at, or matched side by side
against the artwork of Clip Studio Paint or of any other program,
icon set or web site. Pictures everybody uses for an idea (a
magnifier for search, a bin for delete, a folder) are fine, drawn our
own way. Where an idea has no such picture, Sue invents one, and the
tooltip carries the name.

# The grid

- The canvas is 24 by 24 units, x to the right and y down. The live
  area is the middle 20 by 20: nothing, the width of the pen
  included, comes nearer than 2 units to the edge of the canvas.
- Every icon is fitted to one of four keyline shapes ([`Keyline`]),
  all centered on the canvas, so that icons of different outlines
  look the same size side by side: a circle 20 across, a square of
  18, a wide box of 20 by 16 and a tall box of 16 by 20. The outside
  of the pen touches the keyline; it does not cross it.
- A straight stem that runs along an axis lies on x.75 when it is
  left of or above the middle of the canvas and on x.25 when it is
  right of or below it, so that its outer side is on a whole unit. A
  stem on the middle itself stays there. The top of a curve (the
  side of a ring, the lobe of a heart) follows the same rule wherever
  the picture allows it. Drawn like that, an icon is on whole pixels
  at 24 and 48 pixels as it is, and what is written is what is seen;
  at every other size the pixel fitting ([`fit`]) moves stems and the
  tops of curves to where they are sharp. A stem written elsewhere is
  moved at 24 too, by up to half a unit, which is why a test refuses
  it.
- Other points sit on the quarter unit grid where the picture is
  free, and where the geometry decides (a tangent, the points of a
  star) they are written to two or three decimals.

# The pen

- One weight: 1.5 units, which is 1.5 points at the default size of
  24 points. Round caps, round joins. Nothing is drawn with a second
  weight; the pen belongs to the stroker, not to the drawing, so the
  weight of the whole set is one number ([`weight`]).
- Corners of an outer shape are rounded with a radius of 2 units
  along the middle of the pen, corners of a detail inside with 1. A
  corner that is meant to be a point (the tip of an arrow, the fold
  of a page) is left to the round join.
- Two lines never come nearer than one pen: 1.5 units of clear space
  between the sides of two strokes, so 3 units between their middles.
- Sizes, in points: 16 (menus, tree rows, tabs), 20 (dense palettes),
  24 (toolbars, the default), 32 (touch bars), 48 and 64 (Hub tiles,
  dialogs). [`weight`] gives the pen for each: 1.25 points at 16, so
  that small icons do not clog, 1.5 from 20 to 24, and in proportion
  above (2 at 32, 3 at 48).

# The two styles

- [`IconStyle::Line`] is the style of every icon: one line of one
  weight, with at most one small solid accent (a dot, the head of an
  arrow, the fold of a page). No second tone, no translucent fill.
- [`IconStyle::Solid`] exists only for icons that are the "on" half
  of an on and off pair (a pin, a heart, an eye, a lock, a star): the
  same outline, filled. An icon without a solid twin is drawn as its
  line for both styles.

# Writing an icon

An icon is an [`Art`]: its keyline and its [`Part`]s, each a string
of SVG path data restricted to `M L H V C Q A Z` ([`path`]). A part
is stroked with the pen, filled, or cleared (a gap cut into what was
drawn before it). In a filled part, a subpath that runs the other way
round than the one it lies in is a hole. The art lives in one file
per group, so that two people drawing never edit the same file, and
the icon gets one line in the table at the end of this file: its
description, its name in Rust, its name as a string and its art.

Names say what the picture is or does (`Layer`, `LayerNew`,
`layer-new`), with `Left Right Up Down` for directions. An icon is
never named after where it is used, or after another program's word
for it.

A name is saved data and never changes once released: icon packs and
the icons people replace one by one are files named after it
([`pack`], `docs/icon-packs.md`), and a ledger test
(`tests/icon_names.rs`) fails when one disappears.

# How an icon reaches the screen

The path data is cut into straight pieces a fiftieth of a pixel true
([`path`]), fitted to the pixel grid ([`fit`]), stroked into polygons
with round caps and joins ([`stroke`]) and filled into a tile of
coverage at exactly the number of pixels it will cover ([`raster`]).
The tile is kept as a texture, one per icon, style and size (the
`cache` module), and drawn as one quad whose corners are on whole
pixels, multiplied by the tint. Nothing is tessellated per frame and
every edge is anti-aliased by area. [`svg`] writes the same art as an
SVG file and [`sheet`] draws the contact sheet the set is reviewed
on.

What is drawn for an icon can be replaced: by a single icon a person
put in place of it, else by the icon pack they chose, else it is
Sue's own ([`pack`]). The set an egui context draws from is swapped
with [`pack::show`], and the next frame draws the new icons.
