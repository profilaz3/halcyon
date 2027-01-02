"""Exercise setup through a private AT-SPI bus on headless Wayland.

Use /usr/bin/python3 with the Atspi 2.0 GI bindings, Sway, COSMIC, bubblewrap,
dbus-run-session, at-spi2-core and a software Vulkan driver. Pass a built
halcyon executable. The fixture never starts a desktop service or applies
the draft.
"""
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time


def launch(binary, resolution):
    sway = shutil.which("sway")
    if not sway:
        raise SystemExit("Sway is required for the private Wayland display")
    script = Path(__file__).resolve()
    binary = binary.resolve(strict=True)
    # The private /tmp also covers build directories below it.
    binds = []
    for path in (script, binary, Path(sway)):
        if Path("/tmp") in path.parents:
            binds.extend(("--ro-bind", str(path), str(path)))
    with tempfile.TemporaryDirectory(dir="/tmp", prefix="halcyon-reader-") as home:
        for name in ("run", "config", "data", "state", "cache"):
            (Path(home) / name).mkdir(mode=0o700)
        env = dict(
            PATH="/usr/bin:/bin", LANG="C.UTF-8", HOME=home,
            XDG_RUNTIME_DIR=home + "/run", XDG_CONFIG_HOME=home + "/config",
            XDG_DATA_HOME=home + "/data", XDG_STATE_HOME=home + "/state",
            XDG_CACHE_HOME=home + "/cache", XDG_SESSION_TYPE="wayland",
            GSETTINGS_BACKEND="memory", GIO_USE_VFS="local", GTK_USE_PORTAL="0",
            DBUS_SYSTEM_BUS_ADDRESS="unix:path=" + home + "/no-system-bus",
            LIBGL_ALWAYS_SOFTWARE="1", WGPU_BACKEND="vulkan", LP_NUM_THREADS="2",
        )
        result = subprocess.run([
            "bwrap", "--ro-bind", "/", "/", "--dev", "/dev", "--unshare-net",
            "--unshare-pid", "--proc", "/proc", "--die-with-parent",
            "--tmpfs", "/tmp", *binds, "--bind", home, home, "--chdir", home,
            "dbus-run-session", "--", sys.executable, str(script), str(binary), sway, resolution,
        ], env=env, capture_output=True, text=True, timeout=100)
        if result.returncode or "panicked at" in result.stderr:
            sys.stderr.write(result.stderr)
            raise SystemExit(f"Setup accessibility failed at {resolution}")
        sys.stdout.write(result.stdout)


def wait(reason, check, timeout=12):
    until = time.monotonic() + timeout
    while time.monotonic() < until:
        if value := check():
            return value
        time.sleep(0.06)
    raise TimeoutError(reason)


def check_setup(binary, sway, resolution):
    home = Path.home()
    run = home / "run"
    if not (str(home).startswith("/tmp/halcyon-reader-") and Path.cwd() == home
            and os.environ["XDG_RUNTIME_DIR"] == str(run)):
        raise RuntimeError("Missing private test home")

    processes = []

    def start(*args, **overrides):
        process = subprocess.Popen(args, stdout=subprocess.DEVNULL, env={**os.environ, **overrides})
        processes.append(process)
        return process

    def bus(method, *args):
        return subprocess.check_output([
            "gdbus", "call", "--session", "--dest", "org.a11y.Bus",
            "--object-path", "/org/a11y/bus", "--method", method, *args,
        ], text=True, timeout=6)

    try:
        config = home / "sway"
        config.write_text(f"xwayland disable\noutput HEADLESS-1 mode {resolution}\n"
                          "seat seat0 fallback yes\ndefault_border none\n")
        start(sway, "--unsupported-gpu", "-c", str(config), WLR_BACKENDS="headless",
              WLR_LIBINPUT_NO_DEVICES="1", WLR_RENDERER="pixman", WLR_HEADLESS_OUTPUTS="1")

        def display(exclude=None):
            return next((p.name for p in run.glob("wayland-*")
                         if p.name != exclude and p.is_socket()), None)

        parent = wait("Sway display", display)
        start("cosmic-comp", "--no-xwayland", WAYLAND_DISPLAY=parent)
        os.environ["WAYLAND_DISPLAY"] = wait("COSMIC display", lambda: display(parent))
        subprocess.run(["dbus-update-activation-environment", "WAYLAND_DISPLAY"], check=True)
        address = bus("org.a11y.Bus.GetAddress").split("'")[1]
        if not address.startswith(f"unix:path={run}/"):
            raise RuntimeError("Accessibility bus is outside the test session")
        os.environ["AT_SPI_BUS_ADDRESS"] = address
        start("/usr/libexec/at-spi2-registryd")
        wait("AT-SPI registry", lambda: "org.a11y.atspi.Registry" in subprocess.check_output([
            "gdbus", "call", "--address", address, "--dest", "org.freedesktop.DBus",
            "--object-path", "/org/freedesktop/DBus", "--method", "org.freedesktop.DBus.ListNames",
        ], text=True, timeout=3))
        bus("org.freedesktop.DBus.Properties.Set", "org.a11y.Status",
            "ScreenReaderEnabled", "<true>")

        import gi
        gi.require_version("Atspi", "2.0")
        from gi.repository import Atspi, GLib
        Atspi.init()
        context = GLib.MainContext.default()
        desktop = Atspi.get_desktop(0)
        draft = home / "data/halcyon/setup-wizard.json"
        app = start(binary, "--settings")

        def find(label, role=Atspi.Role.PUSH_BUTTON):
            while context.pending():
                context.iteration(False)
            if app.poll() is not None:
                raise RuntimeError(f"Settings exited before {label}, status {app.returncode}")
            desktop.clear_cache()
            pending = [desktop]
            while pending:
                node = pending.pop()
                if node is None:
                    continue
                try:
                    if node.get_role() == role and node.get_name() == label:
                        return node
                    if node.get_role() == Atspi.Role.APPLICATION and node.get_name() != "halcyon":
                        continue
                    pending.extend(node.get_child_at_index(i) for i in range(node.get_child_count()))
                except GLib.Error:
                    # A page transition can retire nodes during enumeration.
                    continue
            return None

        def get(label, role=Atspi.Role.PUSH_BUTTON):
            return wait(label, lambda: find(label, role))

        def click(node):
            if not node.get_state_set().contains(Atspi.StateType.ENABLED):
                raise AssertionError(f"Disabled control {node.get_name()}")
            if not node.do_action(0):
                raise AssertionError("Control refused activation")

        def focus(node):
            if not node.grab_focus():
                raise AssertionError("Control refused focus")

            def focused():
                while context.pending():
                    context.iteration(False)
                node.clear_cache()
                return node.get_state_set().contains(Atspi.StateType.FOCUSED)

            wait(f"Focus {node.get_name()}", focused)

        def saved():
            return json.loads(draft.read_text()) if draft.exists() else {}

        later = get("Set up later")
        focus(later)
        browse = get("Choose a look")
        click(browse)
        treeline = get("Treeline")
        try:
            if browse.do_action(0):
                raise AssertionError("Welcome action still active after leaving")
        except GLib.Error:
            pass  # The registry has already retired this accessible object.
        focus(treeline)
        # Retain this exact object across Settings' five-second refresh.
        time.sleep(5.5)
        click(treeline)
        wait("Treeline selected", lambda: saved().get("look") == "treeline")
        for action, step in (("Choose widgets", "widgets"),
                             ("Dock and panel", "bars"),
                             ("Back", "widgets")):
            click(get(action))
            wait(step, lambda: saved().get("step") == step)
        # Sets, order and the less common widgets wait behind one row.
        click(get("More widgets"))
        initial = saved()["widgets"]
        focus(get("Use the Focus widget set"))
        click(get("Use the Focus widget set"))
        wait("Focus set", lambda: "focus" in saved()["widgets"]["selected"])
        get("Reset to starting widgets")
        get("Clear all widgets")
        click(get("Undo widget change"))
        wait("Restored selection", lambda: saved()["widgets"] == initial)
        habits = get("Add Habits")
        focus(habits)

        def revealed():
            pos = habits.get_extents(Atspi.CoordType.WINDOW)
            footer = get("Review setup").get_extents(Atspi.CoordType.WINDOW)
            return 0 < pos.y and pos.y + pos.height < footer.y

        wait("Focused widget scrolled above footer", revealed)
        click(habits)
        wait("Habits selected", lambda: "habits" in saved()["widgets"]["selected"])
        get("Remove Habits")
        if resolution == "1024x700":
            # Six cards exceed the compact desktop. Check the actual
            # disabled action and its remedy before making more room.
            def crowded():
                button = get("Review setup")
                return ("needs more room" in (button.get_description() or "")
                        and (button.get_action_iface() is None or button.get_n_actions() == 0))

            wait("Placement warning and disabled Review", crowded)
            click(get("Combine clock, weather and calendar", Atspi.Role.TOGGLE_BUTTON))
            wait("Daily overview", lambda: saved()["widgets"]["grouped"])

            def available():
                button = get("Review setup")
                return button.get_action_iface() is not None and button.get_n_actions() == 1

            wait("Review enabled again", available)
        click(get("Review setup"))
        wait("Review", lambda: saved().get("step") == "ready")
        get("Change Widgets")
        sharing = get("Help improve Halcyon", Atspi.Role.TOGGLE_BUTTON)
        focus(sharing)
        if sharing.get_description() != "Share usage data":
            raise AssertionError(f"Unexpected sharing description: {sharing.get_description()!r}")
        checked = sharing.get_state_set().contains(Atspi.StateType.CHECKED)
        details = get("What data is shared?")
        focus(details)
        click(details)
        click(get("Hide usage details"))
        get("What data is shared?")
        sharing = get("Help improve Halcyon", Atspi.Role.TOGGLE_BUTTON)
        if sharing.get_state_set().contains(Atspi.StateType.CHECKED) != checked:
            raise AssertionError("Reading the usage details changed the sharing preference")
        click(get("Expand desktop preview"))
        click(get("Compare"))
        get("Compare, selected")
        click(get("Back"))
        get("Apply and finish")
        original = saved()
        if original["step"] != "ready":
            raise AssertionError("Lost Review after comparison")
        click(get("Close window"))
        if app.wait(timeout=10) or saved() != original:
            raise AssertionError("Closing changed the setup draft")
        # A close from the AT-SPI queue used to sometimes poll a completed
        # window future. Each cycle must exit cleanly and preserve the draft.
        for cycle in range(3):
            app = start(binary, "--settings")
            # Only the first start opens setup by itself. Home offers it now.
            click(get("Resume setup"))
            focus(get("Apply and finish"))
            if saved() != original:
                raise AssertionError("Reopening lost the Review choices")
            click(get("Close window"))
            status = app.wait(timeout=10)
            if status or saved() != original:
                raise AssertionError(f"Resumed close {cycle + 1} failed, exit status {status}")
        print(f"AT-SPI passed at {resolution} for setup, scrolling, comparison, close and resume")
    finally:
        for process in reversed(processes):
            process.terminate()
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()
                process.wait()


if __name__ == "__main__":
    if len(sys.argv) == 2:
        for dimensions in ("1024x700", "1280x800"):
            launch(Path(sys.argv[1]), dimensions)
    elif len(sys.argv) == 4 and sys.argv[3] in ("1024x700", "1280x800"):
        check_setup(*sys.argv[1:])
    else:
        raise SystemExit(f"usage: {sys.argv[0]} HALCYON_BINARY")
