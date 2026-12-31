# Tool arc tools without a 3D icon

Generated; do not edit. After adding models to `exports/` (and `exports/icons.json`), rewrite it with:

```sh
SOLIDCRAFT_WRITE_MISSING_3D=1 cargo test -p solidcraft-ui-egui the_missing_3d_icons_list_is_current
```

Every tool the headset's tool arc can show (every tab's row, its columns and the arranging "+" palette) with no model in `exports/icons.json`, neither its own (`tool_` and the command's id with an underscore for each dot) nor its icon id's: it shows its 2D icon. 373 of 373 tools have a 3D icon, 100 of them their own; 0 tools below have none, 0 icon ids to model. A tool on more than one tab is listed under each.
