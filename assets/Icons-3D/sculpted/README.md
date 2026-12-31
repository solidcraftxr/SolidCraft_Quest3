# SolidCraft 3D tool icons for the headset

375 icons as small 3D models, one for each desktop SVG master, plus 39 aliases (414 runtime
ids). The headset's tool arc and tool ring show them. Desktop SVG masters and the app's icon
assignments are unchanged.

This is the second set (2026-12-31). Every icon of the first set was reviewed against its 2D
icon: 349 were redrawn so that the model is the thing itself in space, not a drawing with depth,
and 26 were kept as they were. `review.md` has one row per icon with the verdict and why.

Added later the same day: 150 models more, which no desktop SVG master stands behind one for
one. A microphone (`microphone`); the 30 kinds of work the tool arc is laid out by (`kind_*`,
all one toolbox with the kind's sign on it); 33 tools of the arc that had no model; and 86
own models (`tool_<command id>`) for tools that were shown with another tool's. With 6 ids
that take another icon's parts that is 570 runtime ids and 1,324 part files. Their rows are in
`review.md`, their pictures in `review/11_*` to `14_*` (14: every group that shared a model,
side by side).

## What is here

| Path | What |
|---|---|
| `exports/` | what the app reads: 882 GLB colour parts and `icons.json`, which maps every id to its parts |
| `source/` | nine Blender files, one per family, with every icon as editable objects |
| `review/` | 20 sheets: the 2D icon, the first set's model, the new model from the front and from above |
| `review.md` | the verdict on every icon, and what a model was judged by |
| `validation.json` | the measured checks of every icon |
| `catalog.json`, `aliases.json` | every master's id and family, and which ids share a master (the sizes and triangle counts in `catalog.json` are the first set's) |
| `missing-in-app.md` | the tools the tool arc shows that have no 3D icon yet (kept current by a test) |
| `attribution-rows.md` | the provenance row of every file here |

## The models

- An icon's longest side is 45 mm (0.045 m); its parts share the whole icon's middle. Files are
  in metres, +Y up, +Z toward the viewer, with no tilt and no outline baked in: the app tips an
  icon back and draws its highlight itself.
- One to four colour parts an icon. A part's role is the last word of its file name: `light`,
  `mid`, `dark`, `accent` or `glass`. The app paints each role; the accent takes the colour of
  the tool's group.
- 28 to 1,492 triangles an icon, 291,500 in all. Meshes are closed and welded, with outward
  winding and no zero-area faces. The depth of the 45 mm cube is not filled where an icon does
  not need it: an icon is read from the front.
- Marks that only point something out (arrows, dimension lines, dashes) are slimmer than the
  thing they point at and lie in its plane.

## What was checked, and what was not

Measured for all 375: size, middle, closed meshes, winding, triangle counts, gaps between
parts, and that every id of `icons.json` has its files. The app's own reader
(`crates/vr/src/icon_models.rs`) reads all 570 ids. Every redrawn icon was looked at beside its
2D icon, from the front, from above and at 64 pixels.

Not yet judged in the headset: readability at arm's length, the highlight's outline, and how
the icons look side by side in the tool arc.

All artwork is original and refers only to SolidCraft's own SVG icons in
`crates/look/icons/design/svg/model`. No other product's artwork and no third-party model was
used.
