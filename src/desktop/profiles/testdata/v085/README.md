# Halcyon 0.8.5 compatibility samples

These files are synthetic. Keep their original bytes so a change to the current
writer cannot also change the inputs used to check an upgrade.

* The 0.8.5 Linux package wrote `config.json` and `design-v1.json` in an
  isolated home using `--edit-widget-config` and `--migrate-design`. The example
  has a clock on a second display, hidden widgets, a private calendar, project
  preferences and an unknown key. The first change of style on that desktop
  produced `before-themes.json`.
* The 0.8.5 exporter (source `9549e5e61`) wrote the files under `packages/`.
  They cover a built-in picture, an embedded 32 × 24 PNG and a remix that
  references its parent. The last two use the package tests’ synthetic artwork
  and credits.

`every_look_keeps_a_085_desktop_recoverable` loads the settings with and
without the optional panel, applies looks and checks the files after Undo.
`packages_exported_by_085_still_open_with_their_original_assets_and_credits`
checks import, attribution, picture hashes and re-export.

## Checking an upgrade on COSMIC

Use a disposable desktop for this check. Start with separate panel groups,
a nondefault gap and a saved layout for a second display. Update in place
and check the applets, group positions and widget visibility before changing
anything. Opening a preview should leave all of them alone.

Try each Spine choice in a fresh test home so the first Apply has to prepare
the icons. A second click can hide a failure in the first change.

* **Keep my panel** excludes Panel. Apply the remaining parts and check
  that the panel stays on its original edge with the same groups.
* **Apply with a side panel** moves the panel immediately. Check that the
  saved gap, group order and per-display positions are intact.
* After either choice, one **Undo** should restore the previous desktop.
  The next sign-in should still use the same panel implementation.

The native regression tests are `spine_offers_to_turn_off_islands_and_apply`
and `looks_cold_icons_keep_a_following_selection_out_of_the_commit`.

On the standard panel, try **Racing Orange → Match cover**. Check that
applying the theme leaves Islands off. Undo from Looks and verify that
the setup reminder disappears and the original files return unchanged.

Apply again, open **Panel setup**, select **Turn on Islands** and then
**Undo switch**. Return to Looks and undo the theme. The only new setting
should be the dismissed Islands offer on Home. Even a setup that originally
omitted widget sizes and positions should have those sections absent again.
The regression test is
`undo_after_an_islands_choice_removes_only_the_sections_the_look_created`.
