"""Run with python3 scripts/native/display-recovery.py <halcyon binary>.

Requires bubblewrap, dbus-run-session, Sway, swaymsg and software Vulkan.
Exercise tiny-skia and wgpu independently. Verify that a display change
keeps the clipboard connection while replacing widget surfaces.
Only the compositor inside the private home receives output commands.
"""
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
import time

PRIMARY = "HEADLESS-1"
EXTERNAL = "HEADLESS-2"
PAIRED = f"output {EXTERNAL} enable mode 1920x1080 pos 1280 0 scale 1 transform normal"
WIDGETS = {
    "clock": ([0.05, 0.05], [322, 179]),
    "calendar": ([0.05, 0.74], [371, 276]),
    "weather": ([0.95, 0.06], [346, 191]),
    "devbox": ([0.95, 0.8], [362, 303]),
}
# Exercise both policies during the same disconnect.
PREFERENCES = dict(
    widget_display=PRIMARY,
    widget_monitors={
        "weather": dict(display=EXTERNAL, hide_disconnected=True),
        "devbox": dict(display=EXTERNAL, hide_disconnected=False),
    },
    widget_positions={k: v[0] for k, v in WIDGETS.items()},
    widget_sizes={k: v[1] for k, v in WIDGETS.items()},
)


def verify_redraws(trace: str) -> None:
    """Count real submissions before any Settings windows share the trace."""
    startup, begin, rest = trace.partition("Halcyon sample begins")
    sample, end, _ = rest.partition("Halcyon sample ends")
    assert begin and end, "Missing monitor sample"
    surfaces = {
        name: surface for surface, name in re.findall(
            r'get_layer_surface\([^\n]*?wl_surface([@#]\d+).*?"halcyon-([a-z]+)"', startup
        )
    }
    assert WIDGETS.keys() <= surfaces.keys(), surfaces
    # A layer can publish its layout and still be waiting for a frame
    # that never comes. Require a real buffer on every card before any
    # output change or Settings window can cause an incidental redraw.
    mapped = set(re.findall(r'wl_surface([@#]\d+)\.attach\(wl_buffer', startup + sample))
    missing = [name for name in WIDGETS if surfaces[name] not in mapped]
    assert not missing, f"Missing first widget buffers: {missing}"
    frames = Counter(re.findall(r'wl_surface([@#]\d+)\.attach\(wl_buffer', sample))
    counts = {name: frames[surfaces[name]] for name in WIDGETS}
    # A minute boundary can legitimately refresh the clock and calendar.
    # Five one-second readings should still give the monitor more frames,
    # without drawing it twice for each reading.
    others = max(n for name, n in counts.items() if name != "devbox")
    assert 3 <= counts["devbox"] <= 8 and counts["devbox"] >= others + 2, counts
    print("Widget buffer submissions", counts, flush=True)


def verify_layout(state: dict, screens: dict) -> dict:
    """Return normalized rectangles after the compositor and desktop agree."""
    assert state["display"]["ready"]
    # Sway IPC uses integral logical pixels. Halcyon keeps the fractional
    # size (e.g. 1920 / 1.75) so positions survive a round trip.
    rounded = {name: [round(n) for n in size] for name, size in state["monitors"].items()}
    assert rounded == screens, state["monitors"]
    visible = [r for r in state["widgets"] if r.get("presence") == "shown"]
    shown = {r["key"]: r for r in visible}
    assert len(visible) == len(shown), visible
    expected = set(WIDGETS) - ({"weather"} if EXTERNAL not in screens else set())
    assert set(shown) == expected, list(shown)
    rectangles = {}
    for key, row in shown.items():
        target = PREFERENCES["widget_monitors"].get(key, {}).get("display", PRIMARY)
        output = state["widget_displays"][key]
        assert output == (target if target in screens else next(iter(screens))), (key, output)
        x, y = row["position"]
        w, h = row["size"]
        width, height = screens[output]
        assert 0 <= x < x + w <= width and 0 <= y < y + h <= height, row
        for other, (name, left, top, right, bottom) in rectangles.items():
            if name == output:
                assert right <= x or x + w <= left or bottom <= y or y + h <= top, (key, other)
        rectangles[key] = output, x, y, x + w, y + h
    return rectangles


def check(binary: str, sway: str, swaymsg: str) -> None:
    home = Path.home()
    runtime = home / "run"
    if (not str(home).startswith("/tmp/halcyon-displays-") or Path.cwd() != home
            or os.environ["XDG_RUNTIME_DIR"] != str(runtime) or "SWAYSOCK" in os.environ):
        raise RuntimeError("Expected a fresh private display session")
    config = home / "config/halcyon/config.json"
    config.parent.mkdir()
    config.write_text(json.dumps(dict(
        **PREFERENCES, setup_dismissed=True, onboarded=True, usage_enabled=False,
        enabled_widgets=list(WIDGETS), placement=dict(snap=False),
        refresh_intervals=dict(devbox=1, clock=60),
        glance=dict(enabled=False, initialized=True), music=dict(enabled=False),
    )))
    layout = runtime / "halcyon/layout-state.json"
    processes = []

    def start(*args, **environment):
        child = subprocess.Popen(args, env={**os.environ, **environment})
        processes.append(child)
        return child

    def wait(label, condition, timeout=15):
        deadline = time.monotonic() + timeout
        while time.monotonic() < deadline:
            for child in processes:
                if child.poll() is not None:
                    raise RuntimeError(f"{label}, {child.args} exited with {child.returncode}")
            if value := condition():
                return value
            time.sleep(0.1)
        raise TimeoutError(label)

    def ipc(*args):
        command = [swaymsg, "-s", socket, "-r", *args]
        return json.loads(subprocess.check_output(command, timeout=5))

    def change(command):
        reply = ipc(command)
        if not reply or not all(entry["success"] for entry in reply):
            raise RuntimeError((command, reply))

    def settled(label, expected, *, newer_than=None):
        outputs = {o["name"]: [o["rect"]["width"], o["rect"]["height"]]
                   for o in ipc("-t", "get_outputs") if o["active"]}
        assert outputs == expected, (label, outputs)
        # The layout file is published asynchronously after output events.
        # Require a stable reading. Retain the last mismatch for diagnosis.
        last = problem = None

        def aligned():
            nonlocal last, problem
            try:
                state = json.loads(layout.read_text())
                if newer_than is not None:
                    assert state["display"]["epoch"] > newer_than, state["display"]
                current = verify_layout(state, outputs)
            except (FileNotFoundError, AssertionError, KeyError, json.JSONDecodeError) as err:
                problem, last = err, None
                return None
            previous, last = last, current
            return current if current == previous else None

        try:
            rects = wait(label, aligned)
        except TimeoutError as error:
            raise error from problem
        saved = json.loads(config.read_text())
        for key, value in PREFERENCES.items():
            assert saved[key] == value, (label, key)
        print(label, outputs, {key: rect[0] for key, rect in rects.items()}, flush=True)
        return rects

    try:
        sway_config = home / "sway"
        sway_config.write_text(
            f"xwayland disable\noutput {PRIMARY} mode 1920x1080 pos 0 0 scale 1.5\n"
            "seat seat0 fallback yes\ndefault_border none\n"
        )
        compositor = start(
            sway, "--unsupported-gpu", "-c", sway_config, WLR_BACKENDS="headless",
            WLR_LIBINPUT_NO_DEVICES="1", WLR_RENDERER="pixman", WLR_HEADLESS_OUTPUTS="1",
        )

        def find_socket(name):
            return next((path for path in runtime.glob(name) if path.is_socket()), None)

        socket = wait("Sway IPC", lambda: find_socket("sway-ipc.*.sock"))
        wayland = wait("Wayland", lambda: find_socket("wayland-*"))
        os.environ["WAYLAND_DISPLAY"] = wayland.name
        change("create_output")
        change(PAIRED)
        desktop = start(binary, WAYLAND_DEBUG="client")
        primary = {PRIMARY: [1280, 720]}
        paired = {**primary, EXTERNAL: [1920, 1080]}
        original = settled("paired", paired)
        # Layout publication can precede the first buffers. Allow two
        # sampling periods for opening and sizing the four surfaces.
        time.sleep(2.5)
        print("Halcyon sample begins", file=sys.stderr, flush=True)
        time.sleep(5.25)
        print("Halcyon sample ends", file=sys.stderr, flush=True)
        settings = start(binary, "--settings", "home")
        wait("Settings", lambda: "io.github.profilaz3.Halcyon" in json.dumps(ipc("-t", "get_tree")))
        for label, spec, expected in (
            ("portrait", "scale 1.25 transform 90", {**primary, EXTERNAL: [864, 1536]}),
            ("unplugged", "disable", primary),
            ("returned", "enable mode 1920x1080 transform normal scale 1.75 pos 1280 0",
             {**primary, EXTERNAL: [1097, 617]}),
        ):
            change(f"output {EXTERNAL} {spec}")
            settled(label, expected)
        change(PAIRED)
        assert settled("restored", paired) == original
        # No sleeps between requests. Each burst must publish a fresh layout
        # even though the final desktop has exactly the initial geometry.
        for batch in range(6):
            epoch = json.loads(layout.read_text())["display"]["epoch"]
            for _ in range(2):
                change(f"output {EXTERNAL} disable")
                change(f"output {EXTERNAL} enable transform 90 scale 1.75")
                change(PAIRED)
            label = f"rapid reconnect {batch + 1}"
            assert settled(label, paired, newer_than=epoch) == original
        compositor.terminate()
        compositor.wait(timeout=10)
        for child in (settings, desktop):
            status = child.wait(timeout=10)
            if status != 1:
                raise RuntimeError(f"Expected display loss, got {status} from {child.args}")
        print("Settings and widgets reported display loss and exited.")
    finally:
        for process in reversed(processes):
            if process.poll() is None:
                process.kill()
                process.wait(timeout=5)


def launch(executable: str, backend: str) -> None:
    print("Testing", backend, flush=True)
    tools = [shutil.which(name) for name in ("sway", "swaymsg")]
    if not all(tools):
        raise SystemExit("Install Sway and swaymsg first")
    files = [Path(__file__).resolve(), Path(executable).resolve(strict=True),
             *(Path(name).absolute() for name in tools)]
    binds = []
    for f in files:
        if Path("/tmp") in f.parents:
            binds.extend(("--ro-bind", str(f), str(f)))
    with tempfile.TemporaryDirectory(prefix="halcyon-displays-", dir="/tmp") as d:
        for name in ("config", "run", "state", "data", "cache"):
            (Path(d) / name).mkdir(mode=0o700)
        env = dict(
            PATH="/usr/bin:/bin", HOME=d, LANG="C.UTF-8", XDG_SESSION_TYPE="wayland",
            XDG_RUNTIME_DIR=d + "/run", XDG_CONFIG_HOME=d + "/config", XDG_CACHE_HOME=d + "/cache",
            XDG_STATE_HOME=d + "/state", XDG_DATA_HOME=d + "/data", GSETTINGS_BACKEND="memory",
            DBUS_SYSTEM_BUS_ADDRESS="unix:path="+d+"/no-system-bus", GTK_USE_PORTAL="0",
            LIBGL_ALWAYS_SOFTWARE="1", ICED_BACKEND=backend,
            WGPU_BACKEND="vulkan", LP_NUM_THREADS="2",
        )
        run = subprocess.run([
            "bwrap", "--ro-bind", "/", "/", "--dev", "/dev", "--unshare-net", "--unshare-pid",
            "--proc", "/proc", "--die-with-parent", "--tmpfs", "/tmp", *binds,
            "--bind", d, d, "--chdir", d, "dbus-run-session", "--", sys.executable, *files,
        ], env=env, text=True, stderr=subprocess.PIPE, timeout=120)
        # The clipboard binds the manager once, even when all layers are
        # replaced. A headless seat may have no mouse or keyboard, in
        # which case there is no per-seat get_data_device request.
        binds = sum(".bind(" in line and '"wl_data_device_manager"' in line
                    for line in run.stderr.splitlines())
        if run.returncode or "panicked at" in run.stderr or binds != 1:
            for line in run.stderr.splitlines():
                if not line.startswith("[") or "error" in line.lower() or "panicked at" in line:
                    print(line, file=sys.stderr)
            raise SystemExit(f"Display recovery failed, clipboard manager binds = {binds}")
        print("The clipboard kept a single data device manager.")
        verify_redraws(run.stderr)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run without Python optimization to check assertions")
    if len(sys.argv) == 2:
        for backend in ("tiny-skia", "wgpu"):
            launch(sys.argv[1], backend)
    elif len(sys.argv) == 4:
        check(*sys.argv[1:])
    else:
        raise SystemExit(__doc__)
