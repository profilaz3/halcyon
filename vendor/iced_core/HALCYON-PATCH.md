# Halcyon's iced core patch

This is the MIT-licensed `core/` directory and `LICENSE` from the
[locked iced revision](https://github.com/profilaz3/iced/tree/22c073b9e305d1d4738fd21547763cfcdf852b74/core).
The manifest expands the workspace metadata, lints and dependency pins.
The two root Cargo patches keep iced and libcosmic on the same core.

The one source change is `Tree::diff_children_custom` in
`src/widget/tree.rs`: the state of a named child moves to the child's new
index instead of staying at the old one, where a neighbor used it. See
[ADR 0042](../../docs/adr/0042-widget-state-follows-its-widget.md). Drop this
copy once `pop-os/iced` has the fix.
