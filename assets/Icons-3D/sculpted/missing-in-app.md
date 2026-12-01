# Tool arc tools without a 3D icon

Generated; do not edit. After adding models to `exports/` (and `exports/icons.json`), rewrite it with:

```sh
SOLIDCRAFT_WRITE_MISSING_3D=1 cargo test -p solidcraft-ui-egui the_missing_3d_icons_list_is_current
```

Every tool the headset's tool arc can show (every tab's row, its columns and the arranging "+" palette) whose icon id has no model in `exports/icons.json`: it shows its 2D icon. 293 of 306 tools have a 3D icon; 13 tools below have none, 10 icon ids to model. A tool on more than one tab is listed under each.

## SKETCH

| Command | Label | Icon id to model |
|---|---|---|
| `sketch.cancel` | Cancel | `sketch_cancel` |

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
