# security-mcp: packages, supply chain and security logs (capture, 2026-11-26)

> **Operator:** "package context … take what you can from it all for security-mcp because that is security related … analyze packages, downloads and etc and packages itself more as well and libraries and upgrades, connections all" and "did we capture all findings for deep logs, we can monitor kernel and all? there is a difference between ozone-studio logs and security logs but ensure all handled properly".

**Status:** a capture plus a DESIGN for EDITs. Nothing below is built yet unless it is marked EXISTS.

## 1. What security-mcp has today (EXISTS, read 2026-11-26; read-only by construction)
`tools/security-mcp/server.mjs` (port 3240):
- **Network:** `net_connections` (ss -tunap), `listening_ports`, `exposure_report`.
- **Firewall:** `firewall_status` (nft / iptables; reports permission-denied honestly, never escalates).
- **Processes:** `process_top`.
- **Hardware / host health** (`hardware_health.mjs`, 2026-11-25):
  - `usb_ports`, `usb_events`;
  - `crash_forensics`: the **kernel journal** (`journalctl -k`, per boot), with OOM kills, memory pressure, MCE / hardware errors and panics;
  - `memory_pressure`, `build_guard`, `tool_servers`.
- **Downloads** (`download_check.mjs`):
  - `download_check`: HTTPS only, quarantine, hashes, magic-byte sniff, archive listing without extraction, active-content scan, optional ClamAV, yes/no checks;
  - `download_audit_dir` (retro-audit).
- **Containers:** `container_inspect.mjs`.

## 2. Taken from the removed PackageContext pipeline (19)
The crate was canned: Fetch returned "Package X" with empty fields, and the other actions returned success with nothing. No code was worth porting. Its **contract** is the useful part, and it is kept here as the package record security-mcp should produce:
- the registry (npm / cargo / pip / …), name, version;
- description, keywords;
- dependencies;
- the API summary and usage patterns (the API context is already real in **package_link** (32): linked manifests);
- last updated.

## 3. DESIGN: package and supply-chain analysis in security-mcp (EDIT; read-only, no installs)
1. **`package_inventory`:** every installed package with its version and source. Sources:
   - pip (each venv under tools/ and user-level);
   - npm (lockfiles in tools/*);
   - cargo (Cargo.lock of the host and every pipeline crate);
   - Flatpak;
   - apt / dpkg.

   This is item 8 of `SECURITY_DOWNLOAD_GATE_OPEN_ITEM_2026-11-19.md` ("record every installed package + version + source").
2. **`lockfile_audit`:** pinned or unpinned; hashes present or missing (`--require-hashes`); git or URL dependencies; packages installed without a lockfile entry. Yes/no per check, with evidence.
3. **`advisory_check`:** known vulnerabilities from a LOCAL advisory snapshot (the OSV / RustSec / PyPA databases, downloaded through download_check, never queried per package with our inventory). This is the offline-first equivalent of `cargo audit` / `npm audit` / `pip-audit`. SECURITY_GUIDE §"Run cargo audit regularly" becomes this tool.
4. **`upgrade_diff`:** between two inventory snapshots, what was added, removed or upgraded. It flags a new install script (npm `preinstall` / `postinstall`, setup.py), a changed maintainer or source, and a downgrade.
5. **`package_connections`:** which processes from which package hold network connections. It joins `net_connections` PIDs to executables and then to the owning package (dpkg -S, venv paths, node_modules).
6. **Graph:** inventory, advisories and connections are recorded as a graph (package → dependency, package → process → connection), so the engine views show them. No confidence scores; checks are yes/no.

## 4. Logs: two different things, both handled
| kind | what it is | where it lives (EXISTS) | gap → EDIT |
|---|---|---|---|
| **Ozone-Studio logs** (the system's own activity) | walks, stages, model calls, executor spans, meta-loop calls, guardrail layers | `zsei_data/capture/call_spans.jsonl`, `walk_metrics.jsonl`, `/callgraph/live`, `/callgraph/runs`, `/callgraph/system`, `/callgraph/meta` (the meta loops: amt_loop, assistant, i_loop, keyword_settle, meta_loop); UI: CallGraphView, ModelSwitchTimeline, the engine view's loops plane, the Meta pane's I-Loop shortcut; `journalctl -u ozone-studio` for host stderr | **UI:** a plain log list (filter by loop, stage, pipeline, error) over these routes, for anyone who wants text rather than the graph view. This replaces the removed LogViewer (37), which returned two canned 2023 lines |
| **Security logs** (the machine) | kernel, auth, firewall, USB, OOM / hardware, package installs | kernel journal via `crash_forensics` (per boot, on request) | (a) **`auth_events`:** journalctl `_COMM=sshd` / sudo / su / polkit / login failures (read-only; reports permission-denied honestly). (b) **`kernel_watch`:** a FOLLOWING kernel-journal reader (`journalctl -k -f` as a stream into the graph): OOM, segfaults, USB, audit / AppArmor denials, module loads. (c) **`audit_log`:** auditd / AppArmor when present and readable; otherwise an honest "not readable as this user". (d) **`package_events`:** apt / dpkg / pip / npm install history (§3). All are READ-ONLY. Continuous watching follows the same rule as the microphone: the operator turns it on, and it is off by default |

**Rule kept:** security-mcp never escalates (no sudo) and never mutates. Root-only sources are reported as unreadable, never as empty.

## 5. Recorded so nothing is dropped
- Download gate items 8 (inventory) and 10 (retro-audit of tools venvs / Flatpak) stay open in `SECURITY_DOWNLOAD_GATE_OPEN_ITEM_2026-11-19.md`; §3 is their tool design.
- The USB xHCI resume fault (RE_PROFILES_AND_ANDROID_OTG_CAPTURE §) was found by `usb_events` / `crash_forensics`. Its fixes need root, and none is applied.

## 6. BUILT (EDITED; parse-checked with `node --check`, not run) 2026-11-26
`tools/security-mcp/packages_logs.mjs`, registered in `server.mjs` (PKG_TOOLS):
- package_inventory, lockfile_audit, upgrade_diff;
- advisory_check: exact version matches against a LOCAL OSV snapshot; ranges are counted, not evaluated;
- package_connections;
- auth_events, package_events;
- kernel_events: poll by cursor, so continuous watching = operator-scheduled calls;
- audit_log.

All read-only and never escalating; unreadable sources are reported.

**Also:** `process_top`'s hidden cap (default 15, clamp 100) is removed; a caller limit is honoured as given.

**Still open:**
- recording these results as graphs (§3.6);
- a version-RANGE engine for advisory_check;
- the advisory snapshot DATA (through download_check).
