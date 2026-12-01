# SolidCraft Sculpted VR icons

375 desktop SVG masters translated into editable 3D tool icons, plus 39 aliases (414 runtime ids). Desktop SVG masters and app assignments are unchanged.

Open [the current review PDF](review-workbook/round-02-first-five/solidcraft-icon-review-round-02.pdf), [the searchable gallery](gallery.html), or [the all-icons Blender grid](overview/solidcraft-all-icons-grid.blend).

## First five document pages - round 02

The 18 requested model revisions are implemented. All 24 comments from the first five document pages are retained in the new 68-page review PDF, with 2D reference images to the left of the 3D models, six entries per full page, and editable comment fields. Matching SVG pages are in `review-workbook/round-02-first-five/svg-pages/`.

Body, Boss, Boundary Fill, Bounding Solid, Box and Drive remain as approved. Their exports and the other 351 unaffected masters are byte-identical to the previous library. The original annotated PDF in `review-workbook/6-per-page/` is not overwritten. The revised PDF is a separate file.

See [the revised models](review-workbook/round-02-first-five/revised-icons.png) and the adjacent `revision-report.json` for the exact comments, implemented changes and triangle counts.

## Runtime files and measured limits

`exports/` contains 891 GLB colour parts (14.55 MB) plus `icons.json`, a flat mapping from every master/alias id to its part filenames. Load all listed parts at the same transform. Aliases reuse the same files. Mesh exports are GLB only; no OBJ, textures or UV-dependent materials are supplied.

Every icon's longest dimension is 45 mm (0.045 m). Parts share the complete icon's bounding-box centre. Files use metres, +Y up and +Z front, with no baked presentation tilt or hover outline. Runtime orientation and selection effects stay in app code.

There are 1-4 colour parts and 28-1440 triangles per complete icon (230,356 triangles across unique masters). Simple forms deliberately stay below the suggested 300-triangle lower target. None exceed 1,500 triangles. 76 thin symbols use rounded neutral tiles. All icons fill at least 75% of width and height except the user-requested short, low-profile or elongated forms: Boss, Curvature Map, Dome and End Cap.

Filename suffixes identify `light`, `mid`, `dark`, `accent` or `glass`. The app assigns materials by role. Box's native/GLB glass material has a pale orange tint and alpha blending; the app's glass material may override its colour. `aliases.json` also lists aliases whose masters fall outside the requested model folder; those have no new model here.

## Edit in Blender

The nine `source/*.blend` family files are the editable authority. They open as upright X/Z grids, with 92 mm column spacing, 85 mm row spacing, and names underneath. Each icon has an empty carrying `desktop_id`, with editable mesh children carrying `colour_role`. Text labels are FONT objects and stay out of GLB exports. Bevels are baked, and meshes include triangulated areas.

The combined `overview/solidcraft-all-icons-grid.blend` contains a convenient separate editable copy of all 375 icons. Changes there do not automatically propagate to the family files. Use family files for normal editing and export.

Blender source coordinates are Z up/front -Y. The export helper converts to glTF Y up/front +Z. The parent's grid placement is excluded; mesh edits and child transforms are included. Preserve the shared centre of colour parts.

Change Principled Base Color to alter preview colour. `Role_accent` is shared within a family; make the material single-user for a change to one icon. Runtime colour overrides still take precedence.

Save the family, load `tools/reexport_glb.py` in Blender's Scripting workspace, and Run Script. It exports the active family as GLB parts, preserves other manifest entries and refreshes aliases. Back up edits first. If colour roles change, remove unreferenced old part files after checking the manifest. Recheck scale/budgets after shape edits; the helper does not regenerate previews or audit reports.

## Verification

All 375 native masters were checked, and all 891 GLBs imported successfully into Blender. Independent GLB checks passed for closed welded topology, outward winding, nonzero triangle areas, normals, scale, bounds and part counts. The review PDF has 375 working multiline fields and preserves all 24 supplied comments. The 67 SVG review pages contain 375 embedded 2D/3D image pairs.

`catalog.json`, `mesh-report.json`, `validation.json`, `glb-audit.json` and `native-audit.json` contain the measured results. In-headset readability, hover outlines and frame-time performance still require testing in the app. Authoring sources and review files need not ship on Quest.

All artwork references original SolidCraft SVGs in `solidcraft/crates/look/icons/design/svg/model`. No commercial CAD artwork or third-party models were used. Exact provenance rows are in `attribution-rows.md`.
