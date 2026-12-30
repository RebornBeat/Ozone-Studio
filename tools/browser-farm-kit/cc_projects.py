"""FORWARDING STUB (2026-12-30). The Command Center is its own tool now: tools/farm-cc/cc_projects.py.

Why this file still exists: the farm stores a THIN LOADER inside its Command Center profile (a profile's script cannot be updated in place). That loader was written with KIT_DIR = this folder and, every loop, executes THIS
file in a namespace that holds {__file__, asyncio, get_state, set_state}. So this file runs the real one in that same namespace, which keeps the live Command Center working with no re-creation. A Command Center created
with `tools/farm-cc/farm_bootstrap_cc.py --apply --replace` points straight at tools/farm-cc and no longer needs this stub; then it can be deleted.
"""
import os as _os

_REAL = _os.path.join(_os.path.dirname(_os.path.abspath(__file__)), "..", "farm-cc", "cc_projects.py")
with open(_REAL, encoding="utf-8") as _f:
    exec(compile(_f.read(), _REAL, "exec"), globals())
