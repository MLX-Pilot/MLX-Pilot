import subprocess
import sys
import unittest
from pathlib import Path


class WindowsNoConsoleTest(unittest.TestCase):
    @unittest.skipUnless(sys.platform == "win32", "Windows process flags")
    def test_strata_python_children_have_no_console(self):
        shim = Path(__file__).with_name("windows_no_console.py").read_text(encoding="utf-8")
        subprocess.run(
            [sys.executable, "-P", "-c", shim, __file__, "--probe"],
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
