import os
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path


class ControlLauncherTest(unittest.TestCase):
    shim = Path(__file__).with_name("control_launcher.py").read_text(encoding="utf-8")

    def test_only_the_verified_local_feed_resolves_against_the_release(self):
        with tempfile.TemporaryDirectory() as root:
            package = Path(root, "strata_control")
            package.mkdir()
            (package / "__init__.py").touch()
            (package / "feed.py").write_text(
                "from dataclasses import dataclass\n"
                "class FeedError(Exception): pass\n"
                "@dataclass\nclass Feed:\n    source: str\n"
                "def fetch(source, *, trusted):\n"
                "    assert source == 'local', 'tried a different feed'\n"
                "    if not trusted: raise ValueError('bad signature')\n"
                "    return Feed(source)\n", encoding="utf-8"
            )
            probe = (
                "from strata_control import feed\n"
                "assert feed.fetch('local', trusted=True).source == 'release'\n"
                "try: feed.fetch('https://example.org/latest', trusted=True)\n"
                "except feed.FeedError: pass\n"
                "else: raise AssertionError('accepted an unpinned feed')\n"
                "try: feed.fetch('local', trusted=False)\n"
                "except ValueError: pass\n"
                "else: raise AssertionError('accepted a bad signature')\n"
            )
            for name in ("setup.py", "strata.py"):
                script = Path(root, name)
                script.write_text(probe, encoding="utf-8")
                subprocess.run(
                    [sys.executable, "-c", self.shim, str(script)],
                    env={**os.environ, "STRATA_UPDATE_FEED": "local", "MLX_STRATA_FEED_URL": "release"},
                    check=True,
                )

    @unittest.skipUnless(sys.platform == "win32", "Windows process flags")
    def test_strata_python_children_have_no_console(self):
        subprocess.run(
            [sys.executable, "-P", "-c", self.shim, __file__, "--probe"],
            creationflags=subprocess.CREATE_NO_WINDOW,
            check=True,
        )


if __name__ == "__main__":
    if sys.argv[1:] == ["--probe"]:
        command = [
            sys.executable,
            "-c",
            "import ctypes; print(ctypes.windll.kernel32.GetConsoleWindow())",
        ]
        for flags in (0, subprocess.CREATE_NEW_CONSOLE, subprocess.CREATE_NEW_PROCESS_GROUP):
            result = subprocess.run(
                command, capture_output=True, text=True, check=True, creationflags=flags
            )
            assert result.stdout.strip() == "0", result.stdout
    else:
        unittest.main()
