import inspect
import os
import runpy
import subprocess
import sys


# CREATE_NO_WINDOW on the Rust child does not carry over to Strata's probes.
OriginalPopen = subprocess.Popen
signature = inspect.signature(OriginalPopen.__init__)


class HeadlessPopen(OriginalPopen):
    def __init__(self, *args, **kwargs):
        bound = signature.bind(self, *args, **kwargs)
        flags = bound.arguments.get("creationflags", 0)
        bound.arguments["creationflags"] = (
            (flags & ~subprocess.CREATE_NEW_CONSOLE) | subprocess.CREATE_NO_WINDOW
        )
        OriginalPopen.__init__(*bound.args, **bound.kwargs)


subprocess.Popen = HeadlessPopen
sys.argv = sys.argv[1:]
script = os.path.abspath(sys.argv[0])
sys.path.insert(0, os.path.dirname(script))
runpy.run_path(script, run_name="__main__")
