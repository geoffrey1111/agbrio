"""Run the pinned upstream device CLI with local state outside the repository.

Invoke with the isolated venv's Python. This is a CLI entry point, not an
authorization boundary: follow DEVICE_VALIDATION.md for permitted device work.
"""
import argparse
from importlib.metadata import version
import os
from pathlib import Path
import sys


def main():
    parser = argparse.ArgumentParser(add_help=False)
    parser.add_argument("--tool-root", required=True, type=Path)
    args, upstream = parser.parse_known_args()
    root = args.tool_root.resolve()
    repo = Path(__file__).resolve().parents[3]
    if root.drive.lower() != "d:" or root.is_relative_to(repo):
        raise SystemExit("Device tools/state must be on D outside the repository")
    if version("pymobiledevice3") != "11.69.1":
        raise SystemExit("Expected pinned pymobiledevice3 11.69.1 in the isolated venv")
    state, temp = root / "device-state", root / "temp"
    state.mkdir(parents=True, exist_ok=True)
    temp.mkdir(exist_ok=True)
    os.environ.update(TEMP=str(temp), TMP=str(temp), PYTHONDONTWRITEBYTECODE="1")
    sys.dont_write_bytecode = True
    # Upstream 11.69.1 has no state-root environment override. Keep this narrow,
    # version-checked compatibility seam process-local. No provider homes change.
    import pymobiledevice3.common as common
    common._HOMEFOLDER = state
    from pymobiledevice3.__main__ import main as upstream_main
    sys.argv = [sys.argv[0], *upstream]
    return upstream_main()


if __name__ == "__main__":
    raise SystemExit(main())
