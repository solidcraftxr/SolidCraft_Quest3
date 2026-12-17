---
name: vr-add-string
description: "Use when the VR code (crates/vr-ui, crates/ui-egui/src/vr_*.rs) needs a new piece of text shown to the user in the headset: a message, a label, a settings row's name, a Control layout line. Says which file the key goes in, how the VR code reads it, and what must stay sorted."
---

# A new string in the VR code

The repository's general rules for text are in `.agents/skills/solidcraft-ui-text/SKILL.md`.
This is what the VR code does on top of them.

1. **Pick the key.** `vr.<name>` for text shown in the headset, `prefs.vr.<name>` for the
   Preferences page. Prefixes in use: `vr.context_…` (a row of the headset's settings menu),
   `vr.does_…` (a line of the Control layout view: what an input does), `vr.ctx_…` (a context
   named there), `vr.stick_…` (a word over a stick), `vr.draw_…` and `vr.sketch_…` (messages
   while sketching). Grep the key first: it must not exist.
2. **Put it in a pending file:** `assets/locales/pending/vr-<slug>.json`, one file per feature.
   Add to the feature's file if it has one (`grep -l "vr.<a sibling key>" assets/locales/pending/`),
   else make a new one. Keep the keys sorted. The shape:
   ```json
   {
     "en": {
       "vr.context_double_tap": "Double press selects the whole shape or chain within (s, 0 = off)",
       "vr.context_select_reach": "Select tool: how far round its point it picks (m)"
     }
   }
   ```
   English is required. Other languages (`ar`, `de`, `he`, `ja`, `ko`, `vi`, `zh`) may follow
   later; say in your report that they are owed.
3. **Read it in code** by its key at run time:
   - plain: `solidcraft_ui_text::tr("vr.made_construction")`;
   - with values: `solidcraft_ui_text::format("vr.belt_opening", &[("name", &name)])`, the text
     holding `{name}`;
   - tables take the key itself as a `&'static str` (`label: "vr.context_…"` in
     `context_menu.rs`, `b.set(…, "vr.does_…")` in `control_layout.rs`).
4. **Wording:** plain UK English, short enough for a board in the room, no button names that a
   changed binding would make wrong. Write original text; never copy another product's wording.
5. **When a string is no longer used, remove its key** from every language in the file.
6. Some `vr.` literals are ids, not text keys, and have no entry in any locale file:
   `vr.select`, `vr.construction_line`, `vr.preset.*`, `vr.row.microphone`, and the control
   channel's `vr.state` and `vr.hands`.

A changed locale file makes the next headset build a long one (8 to 10 minutes).
