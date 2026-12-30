"""cc_loader: the THIN stub that is stored in the farm's Command Center profile. It contains no logic: every loop it re-reads cc_projects.py from the Command Center folder (tools/farm-cc; a loader made before 2026-12-30 points at the kit folder, whose cc_projects.py forwards here) and runs one step of it, so a change to the
Command Center is a file edit, never a profile re-creation (a profile's script cannot be updated in place, and the Command Center is a singleton). Created by farm_bootstrap_cc.py with KIT_DIR set. UNRUN (2026-12-25).
"""
KIT_DIR = "/home/rebornbeat/Projects/Ozone-Studio/tools/farm-cc"


async def main(context):
    import os
    # The farm sends every profile to a random big site at start and leaves that tab open (video, ads, dozens of processes). The Command Center never needs a page, so blank it at once.
    for p in list(context.pages):
        try:
            await p.goto("about:blank")
        except Exception:
            pass
    last_id = None
    while True:
        try:
            with open(os.path.join(KIT_DIR, "cc_projects.py"), encoding="utf-8") as f:
                src = f.read()
            ns = {"__name__": "cc_projects_live", "__file__": os.path.join(KIT_DIR, "cc_projects.py"), "asyncio": asyncio, "get_state": get_state, "set_state": set_state}
            exec(compile(src, "cc_projects.py", "exec"), ns)
            last_id = await ns["step"](last_id)
        except Exception as e:  # a broken file on disk must be visible in the farm state, never a dead loop
            try:
                await set_state("ozone~results~command-center", {"ok": False, "error": "cc_loader: " + str(e)[:250], "type": "loader"})
            except Exception:
                pass
            await asyncio.sleep(10)
        await asyncio.sleep(2)
