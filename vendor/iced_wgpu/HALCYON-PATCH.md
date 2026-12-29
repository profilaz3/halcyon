# Halcyon's iced_wgpu patch

This is the MIT-licensed `wgpu/` directory and `LICENSE` from the
[locked iced revision](https://github.com/profilaz3/iced/tree/22c073b9e305d1d4738fd21547763cfcdf852b74/wgpu).
The manifest expands the workspace metadata, lints and dependency pins.
The two root Cargo patches keep iced and libcosmic on the same renderer.

The one source change is `fontdb()` in `src/image/vector.rs`. The first icon in
each window made the renderer look through every installed font a second time,
for icons that contain letters. It now shares one copy of the fonts the text
already uses, made anew only after a font was loaded. See
[ADR 0064](../../docs/adr/0064-settings-opens-sooner.md). Drop this copy once
`pop-os/iced` has the change.
