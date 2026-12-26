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


if sys.platform == "win32":
    subprocess.Popen = HeadlessPopen
sys.argv = sys.argv[1:]
script = os.path.abspath(sys.argv[0])
sys.path.insert(0, os.path.dirname(script))

if os.path.basename(script) in ("setup.py", "strata.py"):
    from dataclasses import replace
    from strata_control import feed

    # Verify the cached feed locally, then resolve relative engine URLs against its pinned release.
    fetch = feed.fetch

    def pinned_feed(source, *args, **kwargs):
        if source != os.environ["STRATA_UPDATE_FEED"]:
            raise feed.FeedError("MLX Pilot only accepts its pinned Strata feed")
        verified = fetch(source, *args, **kwargs)
        return replace(verified, source=os.environ["MLX_STRATA_FEED_URL"])

    feed.fetch = pinned_feed

runpy.run_path(script, run_name="__main__")
