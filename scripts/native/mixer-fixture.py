"""Private PipeWire session for the opt-in mixer control test.

The test passes its own executable here. No session bus, configuration,
PulseAudio socket or physical device monitors are inherited.
"""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def launch(executable):
    with tempfile.TemporaryDirectory(prefix="halcyon-mix-") as home:
        for directory in ("run", "config", "data", "cache", "state"):
            (Path(home) / directory).mkdir(mode=0o700)
        env = {
            "PATH": "/usr/bin:/bin",
            "HOME": home,
            "LANG": "C.UTF-8",
            "GIO_USE_VFS": "local",
            "GTK_USE_PORTAL": "0",
            "XDG_RUNTIME_DIR": home + "/run",
            "XDG_CONFIG_HOME": home + "/config",
            "XDG_DATA_HOME": home + "/data",
            "XDG_CACHE_HOME": home + "/cache",
            "XDG_STATE_HOME": home + "/state",
            "DBUS_SYSTEM_BUS_ADDRESS": "unix:path=" + home + "/unavailable",
            "PULSE_SERVER": "unix:" + home + "/run/pulse/native",
            "HALCYON_MIXER_FIXTURE": home,
        }
        subprocess.run(
            ["dbus-run-session", "--", sys.executable, str(Path(__file__).resolve()), executable],
            env=env, cwd=home, check=True,
        )


def wait(ready):
    start = time.monotonic()
    while time.monotonic() - start < 8:
        try:
            if ready():
                return
        except subprocess.CalledProcessError:
            pass
        time.sleep(0.08)
    raise TimeoutError("Private sound server didn't become ready")


def pactl(*args):
    return subprocess.run(
        ["pactl", *args], timeout=5, capture_output=True, text=True, check=True
    ).stdout.strip()


def test(executable):
    home = os.environ["HALCYON_MIXER_FIXTURE"]
    if not home.startswith("/tmp/halcyon-mix-") or (
        os.environ.get("PULSE_SERVER") != "unix:" + home + "/run/pulse/native"
    ):
        raise RuntimeError("Missing isolated PulseAudio server")
    children = []

    def start(*args):
        children.append(subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))

    try:
        start("pipewire")
        wait(lambda: (Path(home) / "run/pipewire-0").is_socket())
        # Policy only, without the ALSA or Bluetooth hardware monitors.
        start("wireplumber", "--profile", "policy")
        start("pipewire-pulse")
        wait(lambda: pactl("info"))
        for side in ("left", "right"):
            pactl("load-module", "module-null-sink", "sink_name=test_" + side,
                  "sink_properties=device.description=Halcyon-" + side.title())
        pactl("load-module", "module-remap-source", "master=test_left.monitor",
              "source_name=test_mic", "source_properties=device.description=Halcyon-Mic")
        wait(lambda: len(pactl("list", "short", "sinks").splitlines()) == 2)
        pactl("set-default-sink", "test_left")
        pactl("set-default-source", "test_mic")
        start("pacat", "--playback", "--client-name=Halcyon-Lab",
              "--property=application.name=Halcyon-Lab", "--device=test_left", "/dev/zero")
        wait(lambda: pactl("list", "short", "sink-inputs"))
        wait(lambda: pactl("get-default-source") == "test_mic")
        subprocess.run([executable, "--ignored", "--exact", "--nocapture",
                        "widgets::mixer::tests::isolated_pipewire_controls"], check=True, timeout=40)
    finally:
        for child in reversed(children):
            child.terminate()
            try:
                child.wait(timeout=2)
            except subprocess.TimeoutExpired:
                child.kill()
                child.wait()


if __name__ == "__main__":
    run = test if "HALCYON_MIXER_FIXTURE" in os.environ else launch
    run(str(Path(sys.argv[1]).resolve()))
