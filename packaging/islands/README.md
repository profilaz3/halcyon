# Islands — included in Halcyon

The package contains a panel payload, a versioned local compatibility catalog,
read-only diagnostics and a user-session bootstrap. Installation never enables
Islands or restarts a bar. No package script writes a user home.

**New Pop!_OS bundles can start Islands on COSMIC 1.10, 1.11 or 1.12.**
The panel and session must belong to the same supported family. Halcyon
checks the installed host, native interfaces and startup readiness. It
reports applet problems separately and falls back to the standard panel
if startup fails. Previously installed bundles and Fedora packages retain
their own compatibility policies.

The complete session test used COSMIC 1.11 with software rendering. Testing
on 1.12 covered the native probe and a nested desktop. Full hardware login
on 1.12 remains unverified.

Open **Panel** or **Dock**. Choose **Islands** under **Shape**, select
**Turn on**. The panel restarts for a moment and your windows stay open.
**Turn off** restores the standard COSMIC panel the same way and keeps your
saved bar styles and layouts. If this session can't switch, Halcyon says why
and switches at the next sign-in; **Undo switch** cancels that. The first
switch after updating from 0.9.5 or earlier with Islands running needs one
sign-in.
The same controls appear on **Activity island** and in **App settings → Updates**.
Activity island itself works on the standard top panel. On **Activity island**,
use **Add Activity island** or **Remove from panel** to change the applet alone.

Run these commands as your desktop user for diagnostics or terminal management.

```sh
halcyon-islands status --json
halcyon-islands diagnostics
halcyon-islands enable
halcyon-islands disable
```

Enable is explicit and waits for a later login. Unsupported COSMIC versions or failed startup use the
standard panel while retaining your layout. Installed-but-disabled, incompatible
and damaged installations remain manageable. Diagnostics omit private paths,
configuration content and credentials.

The package-owned XDG autostart stages local installed updates only for verified,
previously enabled owned installations. It runs even with Halcyon widgets stopped.
Activation is promised on the **next login after successful staging**; the first
upgrade from 0.2.0 may therefore need a second login. There is no network fetch or
forced live swap. The selector resolves one immutable verified generation, and
Disable unwinds the original restore chain across updates.

A failure marker at `$XDG_STATE_HOME/desktop-cards-panel/failed` (normally
`~/.local/state/desktop-cards-panel/failed`) keeps the standard
panel selected. Updates and Disable do not clear it. Diagnose the native failure
before an intentional retry; automatic staging is not consent to retry a crash.
External edits and unsupported XDG layouts block automatic migration rather than
being overwritten. Keep the installer records if manually managing a source
installation. After package removal, retained generations include `install.py`
for guarded newest-first restoration of those records.

See [the compatibility contract](../../docs/COMPATIBILITY.md) for signed archive
trust, native qualification, exact artifact identity, generation recovery and
reproducible regression commands. Fresh installations of the main Halcyon package
enable the signed APT source by default; activating Islands does not change that
choice. Existing disabled or modified sources stay unchanged. See
[system updates](../../docs/DISTRIBUTION.md)
for enrollment and disabling the source. The Halcyon package is available from GitHub Releases. Upgrades from older split
installations use an empty transitional package; it can be removed after upgrading.
