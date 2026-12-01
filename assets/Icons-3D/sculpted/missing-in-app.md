# Tool arc tools without a 3D icon

Generated; do not edit. After adding models to `exports/` (and `exports/icons.json`), rewrite it with:

```sh
SOLIDCRAFT_WRITE_MISSING_3D=1 cargo test -p solidcraft-ui-egui the_missing_3d_icons_list_is_current
```

Every tool the headset's tool arc can show (every tab's row, its columns and the arranging "+" palette) whose icon id has no model in `exports/icons.json`: it shows its 2D icon. 323 of 346 tools have a 3D icon; 23 tools below have none, 20 icon ids to model. A tool on more than one tab is listed under each.

## MODEL

| Command | Label | Icon id to model |
|---|---|---|
| `sketch.create3d` | 3D Sketch | `sketch3d` |
| `shaft_spline.insert` | Shaft Spline | `shaft_spline` |
| `solid.tab_slot` | Tab and Slot | `tab_slot` |
| `solid.finger_joint` | Finger Joint | `finger_joint` |
| `solid.dogbone` | Dogbone | `dogbone` |

## SKETCH

| Command | Label | Icon id to model |
|---|---|---|
| `sketch.merge_lines` | Merge Lines | `merge_lines` |
| `sketch.cancel` | Cancel | `sketch_cancel` |

## SURFACE

| Command | Label | Icon id to model |
|---|---|---|
| `surface.morph` | Morph | `surface_morph` |

## MANAGE

| Command | Label | Icon id to model |
|---|---|---|
| `config.preview` | Preview Configuration | `eye` |
| `document.units` | Units | `settings` |

## VIEW

| Command | Label | Icon id to model |
|---|---|---|
| `view.navigate` | Navigate View | `orbit` |
| `view.fit` | Fit | `fit` |
| `view.home` | Home View | `home` |
| `view.tool` | Navigation Tool | `orbit` |
| `view.spin` | Continuous Orbit | `spin` |
| `view.visual_style` | Visual Style | `style` |
| `view.grid` | Grid | `style` |
| `view.ground_shadow` | Ground Shadow | `style` |
| `view.navigation_bar` | Navigation Bar | `pan` |
| `view.ribbon_tabs_only` | Ribbon Tabs Only | `chevron` |

## SHEET METAL

| Command | Label | Icon id to model |
|---|---|---|
| `sheet.hardware` | Press-in Hardware | `press_in_hardware` |
| `sheet.corner_join` | Corner Join | `corner_join` |

## WELDMENTS

| Command | Label | Icon id to model |
|---|---|---|
| `weld.create` | Weld | `weld` |
