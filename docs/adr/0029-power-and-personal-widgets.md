# Battery flow and personal desktop tools

## Context

Battery readings belong beside CPU and memory. The briefing, launcher and
scratchpad need independent placement and visibility, including in stacks,
without exposing private contents in a shared design.

## Decision

Add `power` to the existing System Monitor section catalog. Retain older
orders and expose it in the same section editor. Read Linux power supply
attributes during existing monitor refreshes. Follow the [kernel's power
supply units](https://docs.kernel.org/power/power_supply_class.html).
Display battery flow in watts when reported or derived from current and
voltage, and name its direction. When battery watts are absent or idle, use
an active AMD chip's [SoC sensor](https://docs.kernel.org/gpu/amdgpu/thermal.html)
if present. Label this reading **AMD SoC**. On APUs it includes the CPU.
Prefer the boot display device, skip suspended GPUs and never sum chip and
battery readings. Avoid inferring total wall consumption.

Add `briefing`, `quick_launch` and `scratchpad` as opt-in members of the
personal widget set. Use the same saved geometry, stacks, input routing
and visibility controls as other personal widgets. Reuse calendar and
weather data instead of introducing accounts. Store launcher destinations
and scratchpad contents locally, outside the portable appearance. Never
evaluate a launcher entry through a shell. Keep personal contents out of
previews, support exports and usage reports.

## Alternatives

A second hardware monitor duplicates the sampling and layout controls.
Three independent background processes complicate session teardown,
focus and configuration recovery. Including user content in widget
profiles would share destinations and notes by accident.

## Consequences

Older desktops keep their selection. On hardware without telemetry the
monitor explains which data is unavailable. Optional tools incur no
independent polling when hidden. Sharing a layout carries placement
without the owner's private entries.
