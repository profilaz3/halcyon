# Deliver the widget tree to the desktop

## Context

The locked iced runtime creates an AccessKit adapter for each window but
never submits the widgets it draws. With a private AT-SPI registry and the
screen reader enabled, setup exposed an application and an empty frame.
The existing native tests inspect the widget tree before this handoff.
The pinned COSMIC button also consumes a broadcast accessibility click
without checking the target ID.

## Decision

Keep one adapter with its window and submit the current tree, title, focus
and geometry when AccessKit is active. Dispatch supported actions to the
verified focus target through the same controls as keyboard input. Ignore
stale targets and disabled controls. Keep the pinned dependency sources
and licenses, with a local patch limited to the window runtime. No extra
service, user setting, logged content or network access is needed.

## Alternatives and consequences

A second application-level bridge would expose two frames and have to
guess which window owns each control. Updating the full toolkit would also
change rendering and input across all hosts. Keeping a small fork of the
existing runtime adds maintenance until an upstream revision passes the
same checks. Verify a private AT-SPI client can read labels, follow focus,
activate just the requested control and survive closing and reopening a
window. Screen-reader usability on a physical desktop remains a release
check.
