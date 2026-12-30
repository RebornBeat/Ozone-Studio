"""FORWARDING STUB (2026-12-30). The Command Center's one-time steps moved to tools/farm-cc/farm_bootstrap_cc.py; the old command line keeps working through this file:
    python3 -I tools/browser-farm-kit/farm_bootstrap_cc.py --list-projects      (same arguments, same behaviour)
"""
import runpy
import sys
from pathlib import Path

_REAL = Path(__file__).resolve().parents[1] / "farm-cc" / "farm_bootstrap_cc.py"
sys.argv[0] = str(_REAL)
runpy.run_path(str(_REAL), run_name="__main__")
