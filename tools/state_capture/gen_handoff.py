#!/usr/bin/env python3
"""Writes docs/handoff/ : everything left to complete, for a person with no background in this repository.

Hand-written guidance lives in this file; every LIST is generated from the repository (ledger, source scans, git), so re-running after a change keeps the lists true.
Usage (from the repository root):  python3 -I tools/state_capture/gen_handoff.py
The scans are TEXT SCANS, not a compiler: each generated section says what its scan can miss."""
import collections, glob, json, os, re, subprocess

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
OUT = os.path.join(ROOT, "docs", "handoff")
LAST_BUILD = "de7b906"  # 2026-12-01 11:25, "close last audit gaps": the last commit covered by the release build (binary 11:27; e5c42ab "T4 host tests 395/0; release building"). Corrected 2026-12-05 from c34dee7 (Nov 30), which understated the build by 68 commits
MODS = "assets/pipelines/modalities"


def sh(*a):
    return subprocess.run(a, cwd=ROOT, capture_output=True, text=True).stdout.strip()


def read(p):
    try:
        return open(os.path.join(ROOT, p), errors="replace").read()
    except OSError:
        return ""


def rel(paths):
    return sorted(os.path.relpath(p, ROOT) for p in paths)


def cell(s, n=260):
    s = " ".join(str(s).split()).replace("|", "\\|")
    return s if len(s) <= n else s[: n - 1] + "…"


def write(name, text):
    open(os.path.join(OUT, name), "w").write(text.rstrip("\n") + "\n")


def crate_of(path):
    d = os.path.dirname(os.path.join(ROOT, path))
    while d.startswith(ROOT) and d != ROOT:
        if os.path.exists(os.path.join(d, "Cargo.toml")):
            return os.path.relpath(d, ROOT)
        d = os.path.dirname(d)
    return "."


def test_free(text):
    i = text.find("#[cfg(test)]")
    return text if i < 0 else text[:i]


# ───────────────────────────── 00 ─────────────────────────────
def start_here(head):
    return f"""# Start here: finishing Ozone-Studio's open work

Generated at commit `{head}` by `tools/state_capture/gen_handoff.py`. Re-run it after changes.

## The one fact that matters most
**Nothing written after commit `{LAST_BUILD}` (1 December 2026, 11:25) is known to compile, and none of it has been tested or run.**
(That commit is the last one covered by the release build: the host binary in `target/release` is dated 1 December 11:27, and commit `e5c42ab` of 1 December 11:07 records "T4 host tests 395/0; release building". The 68 commits `c34dee7..de7b906` are therefore covered by a build; everything after `de7b906` is not.)
Treat every "built" in these documents as "written and parsed". Start with the build.

## What this repository is
* `src/` — the **host** (Rust): HTTP/gRPC server, orchestration, graph store (ZSEI), policies. Binary `ozone-studio`.
* `assets/pipelines/modalities/<name>/` — one **independent Rust program per modality** (text, code, math, audio … 27 of them). The host runs them as processes and passes JSON.
* `assets/pipelines/{{general,consciousness,shared}}/` — other pipeline programs, and source files shared by `#[path = …]` includes.
* `ui/` — React / TypeScript interface. `tools/` — MCP servers (external tools the host can call) and maintenance scripts.
* A **graph** is nodes and typed edges. Each modality declares its edge types in an enum `<Name>EdgeType` in its `main.rs`.

## Read in this order
| file | what it holds |
|---|---|
| `01_BUILD_AND_TEST.md` | how to build and test safely; every crate and new file; tests still to write; live checks |
| `02_RULES_AND_HOWTO.md` | the project's rules, and step-by-step recipes for the kinds of change that are left |
| `03_NOT_BUILT_AND_ENGINES.md` | every feature, engine and database still missing, with a suggested way to do each, and every failure message in the code |
| `04_READERS_AND_FORMATS.md` | readers that exist, file formats with no reader and why |
| `05_PRODUCERS.md` | graph inputs that nothing fills (why many edge types never appear) |
| `06_RESERVED_RELATIONSHIPS.md` | every declared-but-deliberately-not-emitted relationship type and what would make it work |
| `07_OTHER_EDITS_DECISIONS_DATA.md` | remaining code / text / UI / host edits, open decisions, missing data, leftover cleanup |
| `08_SWITCHES.md` | every `OZONE_*` environment variable |

## Other records (do not delete; they hold history and older open lines)
`docs/MASTER_OPEN_ITEMS_2026-12-01.md` (§M is the current summary) · `docs/FULL_STATE_2026-12-02.md` (§13) · `docs/TO_EMIT_NEXT_ALL_2026-12-02.md` (relationships) ·
`docs/CARRIED_OPEN_ITEMS_ALL_PRIOR_STATES.md` (every open line of all earlier state documents, **not re-checked one by one**) · `CHECKLIST.md` (add to it, never rewrite) ·
`docs/evidence/full-review/TEST_ROWS_PER_EDIT.md` (one row per edit; fill in results as you test) · `AGENTS.md` (rules for coding agents).

## Suggested order of work
1. Build and fix compile errors (`01`). Nothing else can be trusted before this.
2. Run unit tests; write the missing ones.
3. Run one real file per reader and one real model call per judged site.
4. Fill producers (`05`), which makes already-written edges actually appear.
5. Build missing features by priority (`03`), then reserved relationships you decide you want (`06`).

Do not push, and do not sync to the EU server, unless the owner says so.
"""


# ───────────────────────────── 01 ─────────────────────────────
def build_and_test():
    changed = [f for f in sh("git", "diff", "--name-only", f"{LAST_BUILD}..HEAD").split("\n") if f]
    added = [f for f in sh("git", "diff", "--name-only", "--diff-filter=A", f"{LAST_BUILD}..HEAD").split("\n") if f.endswith((".rs", ".ts", ".tsx", ".py", ".mjs"))]
    crates = collections.OrderedDict()
    for f in changed:
        if f.endswith(".rs") and os.path.exists(os.path.join(ROOT, f)):
            if f.startswith("assets/pipelines/shared/"):
                continue
            c = crate_of(f) if f.startswith("assets/") else "."
            crates[c] = crates.get(c, 0) + 1
    shared = [f for f in changed if f.startswith("assets/pipelines/shared/")] + [f for f in changed if f.startswith("shared/")]
    all_crates = rel(os.path.dirname(p) for p in glob.glob(f"{ROOT}/assets/pipelines/*/*/Cargo.toml"))
    tests = collections.defaultdict(list)
    for f in changed:
        if not f.endswith(".rs") or not os.path.exists(os.path.join(ROOT, f)):
            continue
        for m in re.finditer(r"#\[(?:tokio::)?test[^\]]*\]\s*(?:async\s+)?fn\s+(\w+)", read(f)):
            tests[f].append(m.group(1))
    rows = read("docs/evidence/full-review/TEST_ROWS_PER_EDIT.md").split("\n")
    to_write = [r for r in rows if re.search(r"tests? to write|TO WRITE", r)]
    out = [f"""# Build and test

## Safety first: this laptop runs out of memory
7.6 GB RAM. A parallel `cargo check` has killed the whole session before. Always one job, with a memory cap:

```bash
cd <repository root>
export CARGO_TARGET_DIR="$PWD/target/pipelines"   # shared build folder for pipeline crates (the host looks here first)
tools/build_guarded.sh assets/pipelines/modalities/eeg check     # <crate folder> <cargo command>
tools/build_guarded.sh assets/pipelines/modalities/eeg test
unset CARGO_TARGET_DIR && tools/build_guarded.sh . check          # the host
```
`build_guarded.sh` needs `node`, refuses to start with under 4 GB free (`OZONE_BUILD_NEED_MB`), and caps the build at 3.5 GB (`OZONE_BUILD_MAX_MB`).
Release binaries: `scripts/build-pipelines.sh` (rebuilds only crates that already have a release binary; first build of a new one: `OZONE_BUILD_NEW="name"`).
UI: `cd ui && npm run typecheck`, then `npm run dev`. **Never** run `tools/gen_pipeline_crates.py --check-only` casually: it compiles all crates.

## Before building: the cheap checks
```bash
python3 -I tools/edit_check/shape_check.py                                   # syntax + a few shape errors; NOT a type checker (takes minutes)
python3 tools/relationship_audit/audit_relationship_emission.py --check-buckets
python3 tools/relationship_audit/gen_ui_emitted_edges.py --check
```

## Build order
1. Crates that include shared files, because a shared mistake repeats everywhere. Shared files changed since the last build: {", ".join(f"`{s}`" for s in shared) or "none"}.
2. The host.
3. Each changed crate below.
4. The other crates (they may include changed shared files).

Notes: `assets/pipelines/modalities/code/Cargo.toml` gained `quote = "1"`; its `Cargo.lock` needs the root entry updated by the first build. Each `Cargo.toml` is generated by
`tools/gen_pipeline_crates.py` (add new outside crates to its `DEP_TABLE`, never hand-edit the file).

## Changed since the last build (`{LAST_BUILD}`)
| crate | changed `.rs` files |
|---|---|
"""]
    out += [f"| `{'(host, repository root)' if c == '.' else c}` | {n} |\n" for c, n in sorted(crates.items())]
    out.append("\n### All pipeline crates\n" + ", ".join(f"`{c.replace('assets/pipelines/', '')}`" for c in all_crates) + "\n")
    out.append("\n### Files that did not exist at the last build\n" + "".join(f"- `{f}`\n" for f in added))
    out.append(f"\n## Unit tests in changed files ({sum(len(v) for v in tests.values())}); none has been run\n" + "".join(f"- `{f}`: {', '.join(v)}\n" for f, v in sorted(tests.items())))
    out.append("\n## Tests still to write (rows from the test ledger)\n" + "".join(r + "\n" for r in to_write))
    out.append(f"\nThe ledger `docs/evidence/full-review/TEST_ROWS_PER_EDIT.md` has {sum(1 for r in rows if r.startswith('|'))} table lines; record each result there.\n")
    out.append("""
## Live checks after it builds (nothing here has happened)
1. Start the host; open the UI; link one real file for every reader in `04`; confirm a graph appears and that unreadable rows are listed, not silently dropped.
2. Real exports to compare readers against: STEP AP242 with GD&T (the PMI test file is hand-written, so verify it first), MaxQuant `proteinGroups.txt`, `haproxy.cfg`, `bgpdump -m`, `show ip bgp`, pcap and pcapng, OrthoXML, MGF, mzML, ENVI cube and spectral library, FreeCAD `.FCStd`.
3. Judged sites against a real model (`docs/ZERO_SHOT_CALL_REGISTRY.md`). Co-expression asks one question per protein: thousands for a full table. The owner decided there is no cap; `OZONE_JUDGE_INJECT=0` switches judging off.
4. A walk with an attached binary file (the specialist reader must run even if the ordinary build fails).
5. Parity: native Python / Rust code paths (`OZONE_CODE_PARITY=1`) before switching them on; text paths 1 / 2 / 3 on the same files.
6. `docs/MASTER_TEST_GUIDE.md` §30; privacy chip; vote retry; review store; graft provenance; gate spans; cross-modal links.
7. UI: view the graph renderers (node and edge reality styling), App.css duplicates, CHECKLIST items 191–198 and L204–L209.
""")
    return "".join(out)


# ───────────────────────────── 02 ─────────────────────────────
HOWTO = """# Rules and recipes

## Rules the owner has set (follow all of them)
* **Never invent** data, ids, confidence, scores, defaults or labels. What a source does not state stays absent (`Option`, not `0`).
* A number or a static rule only **nominates**. A judgement is a yes/no model question that shows the real evidence, confirmed several times in a row ("strength-N"). No self-reported confidence.
* **Never cap** data (no `take(20)` to cut input, no refusal for size). Split into chunks instead.
* A feature that is not built **fails and says so**. Never return success with nothing computed.
* Never remove or replace working behaviour before the replacement is built, run and checked. Read before deleting.
* A cap or threshold you must have is stated in the output as the rule used.
* Keep records: add a test row, update the open-items list; `CHECKLIST.md` is append-only.
* No fake test data in place of real tests; test the real thing.
* Commit in small steps. Push / EU sync only when the owner says.

## Recipe A — emit a relationship type
1. Find `<Name>EdgeType` and `create_graph` in `assets/pipelines/modalities/<m>/main.rs`.
2. The link must be STATED by a field of the analysis (add one with `#[serde(default)]` if needed) or measured, or judged (recipe C).
3. Before the line `// ── HOOK 1: OnGraphCreated`, push the edge; find existing nodes by `materialized_path` suffix; check that some code really writes that path, or the edge silently never appears.
4. Move the type in `assets/pipelines/modalities/reserved_edge_types.json`, then run the audit (`--check-buckets`) and `gen_ui_emitted_edges.py`. The audit does not count `"Name" => EdgeType::Name` string tables as emitting.
5. Code, math, text and image have their own UI edge files in `ui/src/graphRenderers/`; add the type there.

## Recipe B — add a native file reader
1. Parser in its own file in the modality crate (`mod x;` in `main.rs`), returning what the file states plus a list of unread rows with reasons. Add unit tests. Shared XML reader: `assets/pipelines/shared/xml.rs`.
2. An action `ReadX { path, project_id }` that builds the graph (see `ReadNetworkConfig`, `ReadInteractions`, `ReadOrthoXml`).
3. Route it in `assets/pipelines/shared/modality_ext.rs` → `specialist_readers(path)` (by extension or content signature). This is ADDITIVE: the file keeps its ordinary graph and gains yours.
4. A reader that returns an `analysis` instead of a graph: add it to `reader_action` in `src/orchestrator/specialist_readers.rs`; the host then calls `CreateGraph`. Never invent its parameters.
5. Add the extension to `modality_for_extension` if the file must link at all, and a routing assertion in `src/orchestrator/file_reader.rs` tests.

## Recipe C — add a judged (model-decided) site
1. In the crate: `#[path = "../../../../shared/contracts/k_validation.rs"] mod k_validation;` and `#[path = "../../shared/judge.rs"] mod judge;`.
2. Add `#[serde(default)] judge: bool` to the action.
3. `let yes = judge::confirm(move |p: String| async move { executor.llm_zero_shot(&p, 20).await }, &question, true).await;` and `judge::verdict_record(site, what_nominated, &question, yes)`. Put the real evidence in the question. Write the edge only on yes, with the record on it.
4. Let the host set the flag: `src/orchestrator/adapters.rs` (`JUDGED_ACTIONS`, or the `CreateGraph` pipeline-id list).
5. Add a row to `docs/ZERO_SHOT_CALL_REGISTRY.md`.

## Recipe D — call an external engine or database
1. Look in `tools/` first (existing MCP servers); do not write a second one.
2. Call it through the host's metered `/mcp/call` (see `geo_tool` in the geospatial pipeline). No fallback: if the tool is unreachable, report that.
3. Downloads go through the project's quarantine / download check; record the licence of any database before adding it.

## Recipe E — build what an action refuses
Find the message in `03_NOT_BUILT_AND_ENGINES.md`, replace only that arm's body, keep the honest failure for the cases you still cannot do, add tests, update the ledgers.

## Pipeline ids (used by the host)
Read the table in `src/orchestrator/graphs.rs` (`pipeline_id_for_modality`).
"""


# ───────────────────────────── 03 ─────────────────────────────
ENGINES = [
    ("depth", "Mesh reconstruction from points", "estimate normals, then Poisson or ball-pivoting (own code, or an existing mesh library / tool in tools/mesh-mcp, check it)", "normals or sensor poses must exist or be estimated and labelled as estimated"),
    ("depth", "Frame fusion (TSDF)", "needs per-frame pose and camera intrinsics from the caller; integrate into a voxel TSDF", "never assume poses"),
    ("depth", "Segmentation methods other than Euclidean clustering", "region growing / model fitting", "thresholds from the caller"),
    ("radar", "Raw IQ files, pulse compression, SAR formation", "define the accepted file formats (e.g. SigMF) that STATE sample rate, carrier, PRI; matched filter; SAR back-projection", "refuse when parameters are not stated"),
    ("sonar", "Vendor formats XTF, JSF, S7K, GSF; echo / target detector", "write binary readers from each published specification; detector measures and nominates only", "need real sample files"),
    ("thermal", "Analyze from CSV grid / logs", "accept a format that states unit and layout (or take them from the caller)", "no assumed unit"),
    ("sound", "Vocalization detector, array localisation, spectrogram images, live streams", "signal-processing detector that only measures; localisation needs microphone geometry from the caller", "a judge cannot hear audio"),
    ("haptic", "FSR calibration; slip / deformation detection", "define the calibration file format with coefficient order", ""),
    ("network", "OSPF / IS-IS databases, looking glass", "read the detailed `show ip ospf database router/network` output (summaries lack masks/adjacencies)", "MRT TABLE_DUMP / V2 is read natively; BGP4MP message records are not"),
    ("network", "Network discovery", "only through a real scanning tool the owner authorises (tools/security-mcp: check)", "authorisation required"),
    ("proteomics", "Pathway mapping", "database: Reactome or KEGG (check licence) downloaded or queried through a tool", "no ids may be made up"),
    ("proteomics", "Interaction networks from databases", "database: STRING / IntAct / BioGRID through a tool (SIF files already read)", "check licence"),
    ("proteomics", "Identification and quantification from spectra", "a search engine (e.g. Comet, MSFragger, Sage) + a sequence database; mzML binary arrays must be decoded first", "check tools/proteomics-mcp first"),
    ("proteomics", "Docking, structure prediction", "external engine (e.g. AutoDock Vina, a structure predictor)", "large compute"),
    ("dna", "Annotation, variant calling, structure prediction, multiple alignment, BLAST", "external tools (tools/dna-mcp: check first)", "pairwise alignment is already native"),
    ("chemistry", "SMARTS matching, MACCS keys", "a substructure query engine or a chemistry library through tools/chemistry-mcp", ""),
    ("math", "Multi-symbol equations, general roots, other solving", "a computer algebra engine through a tool", "never present an unverified result as proven"),
    ("geospatial", "Compressed / tiled / BigTIFF GeoTIFF; geographic (degree) grids", "add deflate / LZW decoding and tile reading", "ESRI grids and uncompressed GeoTIFF are read; slope, curvature, fill, watershed, viewshed exist"),
    ("geospatial", "OpenStreetMap queries around a point", "tools/geospatial-mcp `geo_features_near` (check its output format first)", ""),
    ("3D", "Streaming readers for very large meshes", "rewrite STL / PLY / OBJ readers to process in chunks; today a size bound derived from memory refuses", ""),
    ("kinematics", "C3D motion capture; cam profiles other than angle/lift; gear joints from model files", "C3D: read markers and decide how they map to segments; URDF has no gear joint type", "URDF, MJCF, SDF, OpenSim and BVH are read"),
    ("control", "Analyze from other model sources", "a model-file reader that states system matrices", ""),
    ("BCI, hyperspectral, depth, electromagnetic, sonar, haptic, radar, thermal", "Domain export formats (NWB, LAS, GeoTIFF, SigMF, NetCDF …)", "the stored graph holds no recordings, samples or frames for them. A plain view of the stored graph (GraphML / Cytoscape JSON / TSV) IS written by these pipelines since 2026-12-05; store the data first for the domain formats", "nothing reaches ExportProduct from the host or the UI yet: every exporter is callable only by a hand-written pipeline call"),
    ("code", "Data flow across calls / files and for other languages; cross-file identifiers; glob imports; re-exports", "extend the per-language readers and the cross-file index", "see 07"),
]

REFUSAL = re.compile(r"not implemented|not built|not native|nothing was computed|not wired|not supported|is not read|no reader|awaiting|refused|no writer|nothing was written|no analysis was performed", re.I)
# 2026-12-05: "no writer / nothing was written / no analysis was performed" added — the exporters that now write plain views refuse their domain formats in those words,
# and the EEG analyses refuse through a named constant (listed by the `const … &str` rule below; before, none of them appeared here).


def not_built():
    out = ["# Not built: features, engines, databases\n\nEach of these either fails with a message or is absent. The suggested approach is a **suggestion**, not a decision; check `tools/` before writing anything new.\n\n| area | missing | suggested way | note |\n|---|---|---|---|\n"]
    out += [f"| {a} | {b} | {c} | {d} |\n" for a, b, c, d in ENGINES]
    out.append("\n## External tool servers already in `tools/` (check these first)\n" + ", ".join(f"`{os.path.basename(p)}`" for p in sorted(glob.glob(f"{ROOT}/tools/*-mcp"))) + "\n")
    out.append("""
## Every failure / refusal message in the source (generated)
Text scan of string literals in pipeline and host code. It includes refusals that are correct and must stay (bad input, missing parameter), and some in unreachable old code.
It misses failures worded differently, and any function that returns success while doing nothing in a way no scan looks for.
""")
    files = rel(glob.glob(f"{ROOT}/assets/pipelines/**/*.rs", recursive=True)) + rel(glob.glob(f"{ROOT}/src/**/*.rs", recursive=True))
    for f in files:
        if "/target/" in f:
            continue
        hits = []
        for n, line in enumerate(test_free(read(f)).split("\n"), 1):
            s = line.strip()
            if s.startswith("//"):
                continue
            named = re.match(r'(?:pub(?:\([^)]*\))?\s+)?const\s+[A-Z_0-9]+\s*:\s*&str\s*=', s) is not None  # a refusal defined once as a named constant
            for lit in re.findall(r'"((?:[^"\\]|\\.)*)"', s):
                if REFUSAL.search(lit) and len(lit) > 14 and (named or "error" in s or "Err(" in s or "fail" in s or "reason" in s or "err" in s):
                    hits.append((n, lit))
                    break
        if hits:
            out.append(f"\n### `{f}`\n| line | message |\n|---|---|\n" + "".join(f"| {n} | {cell(m, 220)} |\n" for n, m in hits))
    return "".join(out)


# ───────────────────────────── 04 ─────────────────────────────
def readers():
    ext = read("assets/pipelines/shared/modality_ext.rs")
    out = ["# Readers and file formats\n\n## Specialist (additive) readers: how a file reaches them\n| line in modality_ext.rs | modality | action | format |\n|---|---|---|---|\n"]
    body = ext[ext.find("pub fn specialist_readers"):]
    body = body[:body.find("\npub fn ", 10)]
    base = ext[: ext.find("pub fn specialist_readers")].count("\n")
    for n, line in enumerate(body.split("\n"), 1):
        for m in re.finditer(r'one\("(\w+)",\s*"(\w+)",\s*(None|Some\([^)]*\))\)', line):
            if m.group(3) == "Some(f)":
                continue  # the helper closure's own definition, not a route
            out.append(f"| {base + n} | {m.group(1)} | {m.group(2)} | {m.group(3)} |\n")
        for m in re.finditer(r'net\("(\w+)"\)', line):
            out.append(f"| {base + n} | network_topology | ReadNetworkConfig | {m.group(1)} |\n")
    out.append("\n## `Read…` / `Analyze…File` actions in each modality (generated)\n| modality | actions |\n|---|---|\n")
    for p in rel(glob.glob(f"{ROOT}/{MODS}/*/main.rs")):
        names = sorted(set(re.findall(r"ModalityAction::((?:Read|Parse|Import)\w+|Analyze\w*(?:File|Envi|Capture))", read(p))))
        names += sorted(set(re.findall(r"(?:DNA|EEG)Action::((?:Read|Parse|Import)\w+)", read(p))))
        if names:
            out.append(f"| {p.split('/')[-2]} | {', '.join(names)} |\n")
    out.append("\n## Extensions with NO reader, with the reason the program gives (copied from `rejection_reason`)\n"
               "Some formats also have a reader that runs only when a caller supplies parameters (the reason says so).\n"
               "| extensions | reason |\n|---|---|\n")
    rj = ext[ext.find("pub fn rejection_reason"):]
    rj = rj[: rj.find("_ => \"no reader exists")]
    for m in re.finditer(r'^\s*((?:"[^"]*"\s*\|?\s*)+)=>\s*"((?:[^"\\]|\\.)*)"', rj, re.M):
        exts = ", ".join(x or "(none)" for x in re.findall(r'"([^"]*)"', m.group(1)))
        out.append(f"| {exts} | {cell(m.group(2), 300)} |\n")
    out.append("""
Any other unknown extension: "no reader exists for this extension". A linked file without a reader is kept and listed as awaiting; it is never refused for linking.

## Graph-tool routes (`tools/graph-mcp/extractors/`)
""" + "".join(f"- `{os.path.basename(p)}`\n" for p in sorted(glob.glob(f"{ROOT}/tools/graph-mcp/extractors/*.py"))))
    out.append("""
## Readers worth writing next (suggestions)
Proprietary CAD kernels need a licensed library (export STEP instead). Open, documented formats with no reader yet: GeoTIFF, HDF5 / HDF4, SigMF (states its own radio parameters),
XTF / JSF / S7K / GSF (sonar), BAM / BigWig (binary genomics), MJCF, GraphML / GEXF / DOT / Pajek (currently read as plain text), xlsx, archives (unpack, then link members).
""")
    return "".join(out)


# ───────────────────────────── 05 ─────────────────────────────
def producers():
    import collections, sys
    sys.path.insert(0, os.path.join(ROOT, "tools/state_capture"))
    import producer_verdicts as verdicts
    tally = collections.Counter()
    out = ["""# Producers: graph inputs that nothing fills

A builder can only emit an edge if some code (or the caller of `CreateGraph`) fills the list it reads. For each list field of each modality's analysis structure, this table says
whether a TEXT SEARCH finds code inside that crate that fills it. "NONE FOUND" means: a reader, detector or tool is the next piece of work (or the field is meant to come from a
caller / model). The search can miss producers built in unusual ways, and "found" does not mean it works.

**"only from an analysis action result"** (2026-12-03): the list is filled in the `analysis` an analysis action returns, when that action is run and succeeds; nothing reads it from a linked file,
and no step creates a graph from it automatically. In chemistry, `molecules` / `reactions`, and in math, `parse_result` / `proof_analysis`, are carried the same way (the scan cannot see them).
Audio (Transcribe, Diarize, AnalyzeMusic, DetectEvents), image (ArtStudy) and video (DetectScenes, TrackObjects) results are carried inside an analysis MEASURED from the same media.

**Important:** a reader that builds a graph DIRECTLY (KGML, SBML, BioPAX, GMT, network dumps, interaction lists, OrthoXML, GFF3 …) does not fill these lists at all; its edges appear through that
reader even where this table says NONE FOUND for the same modality.

Hand-checked notes on the newest relationship fields are in `docs/TO_EMIT_NEXT_ALL_2026-12-02.md` §E, §F, F.1, F.2.
"""]
    for p in rel(glob.glob(f"{ROOT}/{MODS}/*/main.rs")):
        mod_dir = os.path.dirname(p)
        main = read(p)
        sources = {f: test_free(read(f)) for f in rel(glob.glob(f"{ROOT}/{mod_dir}/*.rs"))}
        structs = re.findall(r"pub struct (\w+(?:AnalysisResult|StatedLinks|Analysis))\s*\{", main)
        rows = []
        for s in structs:
            m = re.search(r"pub struct " + s + r"\s*\{(.*?)\n\s*\}", main, re.S)
            if not m:
                continue
            for field, ty in re.findall(r"^\s*pub (\w+)\s*:\s*(Vec<[\w:<>, ()\[\]]+>|Option<[A-Z]\w+>)", m.group(1), re.M):
                if re.search(r"Option<(String)>", ty) or field in ("processing_notes", "notes"):
                    continue
                found = []
                for f, text in sources.items():
                    for n, line in enumerate(text.split("\n"), 1):
                        t = line.strip()
                        if t.startswith("//") or t.startswith("pub "):
                            continue
                        if (re.search(rf"\.{field}\.(push|extend|append)\(", t) or re.search(rf"\.{field}\s*=[^=]", t) or re.search(rf"\blet (mut )?{field}\b", t) or re.search(rf"\blet \([^)=]*\b{field}\b[^)=]*\)\s*=", t)
                                or re.search(rf"(^|[\{{,]\s*){field}\s*:\s*(?!Vec<|Option<|Vec::new|None\b|vec!\[\]|Default|String::new|&)[a-zA-Z_\[]", t)):
                            # 2026-12-03: a line of `results_as_analysis` only copies an analysis action's result: not a producer of its own
                            carried = re.match(r"if let Some\(v\) = &?out\.", t)
                            found.append(f"{'only from an analysis action result, ' if carried else ''}{os.path.basename(f)}:{n}")
                found.sort(key=lambda x: x.startswith("only from"))
                rows.append((s, field, ty, found[0] if found else "**NONE FOUND**"))
        if rows:
            none = sum(1 for r in rows if "NONE" in r[3])
            out.append(f"\n## {p.split('/')[-2]} — {none} of {len(rows)} list fields have no producer found\n| structure | field | type | filled at |\n|---|---|---|---|\n")
            out += [f"| {a} | {b} | `{c}` | {d} |\n" for a, b, c, d in rows]
            missing = [(a, b) for a, b, c, d in rows if "NONE" in d]
            if missing:
                mod = p.split('/')[-2]
                out.append(f"\n### {mod}: what each unfilled list needs\n| field | kind | how to close it |\n|---|---|---|\n")
                for a, b in missing:
                    kind, note = verdicts.V.get((mod, b), ("**NO VERDICT**", "add one in tools/state_capture/producer_verdicts.py"))
                    tally[kind] += 1
                    out.append(f"| {b} | {kind} | {note} |\n")
    # 2026-12-03: declared lists that no code in their crate READS: a value supplied there is not drawn (it is kept in `supplied_analyses/` beside the graph)
    undrawn = []
    for p2 in rel(glob.glob(f"{ROOT}/{MODS}/*/main.rs")):
        d2 = os.path.dirname(p2)
        code = "".join(test_free(read(f)) for f in rel(glob.glob(f"{ROOT}/{d2}/*.rs")))
        main2 = read(p2)
        fields = []
        for s in re.findall(r"pub struct (\w+(?:AnalysisResult|StatedLinks|Analysis))\s*\{", main2):
            m = re.search(r"pub struct " + s + r"\s*\{(.*?)\n\s*\}", main2, re.S)
            for field, _ in re.findall(r"^\s*pub (\w+)\s*:\s*(Vec<[\w:<>, ()\[\]]+>|Option<[A-Z]\w+>)", m.group(1), re.M) if m else []:
                if field not in ("processing_notes", "notes") and not re.search(rf"\.{field}\b(?!\s*=[^=]|\.push|\.extend|\.append)", code):
                    fields.append(field)
        if fields:
            undrawn.append(f"| {d2.split('/')[-1]} | {len(fields)} | {' '.join(sorted(set(fields)))} |\n")
    if undrawn:
        out.append("\n## Lists no graph builder reads\nA value supplied in one of these is accepted and NOT drawn; the whole supplied analysis is kept in `zsei_data/supplied_analyses/` (host calls only). Closing each one means adding nodes / edges for it in that crate's `CreateGraph` (a text scan: a list read by destructuring would be named here wrongly).\n\n| modality | count | lists |\n|---|---|---|\n" + "".join(undrawn))
    summary = "\n## Verdicts for the unfilled lists\n" + " ".join(verdicts.__doc__.split("\n\n")[0].split()) + "\n\n| kind | lists |\n|---|---|\n"
    summary += "".join(f"| {k} | {n} |\n" for k, n in tally.most_common()) + "\n```\nFORMAT" + verdicts.__doc__.split("FORMAT", 1)[1].rstrip() + "\n```\n"
    out.insert(1, summary)
    return "".join(out)


# ───────────────────────────── 06 ─────────────────────────────
def reserved():
    d = json.load(open(os.path.join(ROOT, MODS, "reserved_edge_types.json")))
    kinds = [
        ("retired on purpose (a more specific type replaced it): leave it unless the owner wants it back", r"superseded|generic|retired|duplicate|redundant|replaced"),
        ("written by another pass: CHECK whether that pass writes it; if not, add it there", r"written by|pass\b|cross-modal|pairing|link"),
        ("needs a judged site (recipe C) over a stated nomination", r"judg|causal|similar|embedding|semantic|meaning"),
        ("needs data / a node / a field the analysis lacks: add a reader or field (recipes A, B)", r"needs|no .* node|not in the analysis|does not|no |without|absent|carries"),
    ]
    typed = set(re.findall(r'type: "(\w+)"', read("tools/graph-mcp/crosslink.mjs")))
    sidecar = read("src/orchestrator/code_relations.rs") + read(f"{MODS}/code/main.rs")

    def routes(m, t):
        out_ = []
        if t in typed:
            out_.append("cross-link rule")
        src = "\n".join(read(f) for f in rel(glob.glob(f"{ROOT}/{MODS}/{m}/*.rs")))
        if re.search(rf'"{t}"\s*=>\s*\w+EdgeType::{t}\b', src):
            out_.append("model-proposed (pipeline)")
        if m == "code" and f'"{t}"' in sidecar:
            out_.append("judged sidecar")
        if t == "SimilarTo" or (m == "math" and t in ("Implies", "Derives", "Generalizes", "Specializes", "Contradicts")) or (m == "dna" and t in ("Regulates", "RegulatedBy")) \
                or t in ("Describes", "Represents", "RepresentedBy", "ImplementedBy", "AppearsIn", "TranscribedTo", "TranscribedAs"):
            out_.append("nominate + judge script")
        return ", ".join(out_) or "**none**"

    out = [f"""# Reserved relationship types: declared, deliberately not emitted

Ledger: `assets/pipelines/modalities/reserved_edge_types.json`. Totals: {d['summary_2026_12_01']}.
To "make a reserved type work": satisfy its reason, emit it (recipe A), delete it from `reserved`, then run the audit. The "kind of work" column is sorted by keywords in the
reason, so read the reason itself before acting.

The last column lists the ways this type CAN be written today (checked in the code):
* **cross-link rule**: a typed rule in `tools/graph-mcp/crosslink.mjs`, applied when the cross-link tool joins two graphs.
* **model-proposed (pipeline)**: the modality has a name → edge row, so its model relation path (`OnInferRelationships`) can emit it.
* **judged sidecar**: code only; written to `graphs/code_semantic_<project>__<relation>.json`, not into the graph.
* **nominate + judge script**: `tools/voicebox-presentation/nominate_similar.py` / `nominate_relations.py` propose pairs, `judge_relationships.py` decides; accepted pairs go into a REVIEW graph, never into the modality graph. None of these scripts has been run on real graphs.
* **none**: nothing can write it; the work is real.
`src/orchestrator/graph_fanout*.rs` only classifies edge names; it writes nothing.
"""]
    total = 0
    counts = collections.Counter()
    sections = []
    for m, types in sorted(d["reserved"].items()):
        if not types:
            continue
        rows = []
        for t, why in sorted(types.items()):
            kind = next((k for k, pat in kinds if re.search(pat, why, re.I)), "read the reason")
            counts[kind] += 1
            total += 1
            rows.append(f"| {t} | {cell(why, 300)} | {kind} | {routes(m, t)} |\n")
        sections.append(f"\n## {m} ({len(types)})\n| type | recorded reason | kind of work | can be written by |\n|---|---|---|---|\n" + "".join(rows))
    out.append(f"\n**{total} reserved types.**\n\n| kind of work | count |\n|---|---|\n" + "".join(f"| {k} | {v} |\n" for k, v in counts.most_common()))
    out += sections
    out.append("\n## Derived by rule (not emitted by a pipeline: the graph derivation engine `src/graph_derive.rs` adds them)\nRules file: `assets/graph_derivation_rules.json`; run with `POST /graph/derive`.\n\n")
    out += [f"- {m}: {', '.join(v)}\n" for m, v in sorted(d.get("derived_by_rule", {}).items())]
    return "".join(out)


# ───────────────────────────── 07 ─────────────────────────────
def other():
    master = read("docs/MASTER_OPEN_ITEMS_2026-12-01.md")
    current = master[master.rfind("## M. CURRENT"):]
    comments = []
    files = rel(glob.glob(f"{ROOT}/src/**/*.rs", recursive=True) + glob.glob(f"{ROOT}/assets/pipelines/**/*.rs", recursive=True)
                + glob.glob(f"{ROOT}/ui/src/**/*.ts", recursive=True) + glob.glob(f"{ROOT}/ui/src/**/*.tsx", recursive=True))
    marker = re.compile(r"//.*\b(TODO|FIXME|XXX|HACK|NOT BUILT|NOT YET|OPEN:|STILL OPEN|In production|placeholder for now|stub for now)\b")
    for f in files:
        if "/target/" in f:
            continue
        for n, line in enumerate(read(f).split("\n"), 1):
            if marker.search(line):
                comments.append(f"| `{f}`:{n} | {cell(line.strip().lstrip('/ '), 200)} |\n")
    dead = collections.Counter()
    for f in files:
        c = read(f).count("#[allow(unreachable_code")
        if c:
            dead[f] += c
    out = ["""# Other edits, decisions, data, cleanup

## Code pipeline
- Data flow across calls and files; other languages (Go, Java, C…); destructuring ASSIGNMENTS without `let/const/var`; later READS of object members, loop-header variables.
- Cross-file references other than annotated types (variables, constants); glob imports; re-exports.
- Rust classes and imports from the native parser (functions only today); non-call uses of imports inside bodies.
- Documentation detection beyond `///`, `/**`, docstrings and Go's convention. Cognitive complexity and Halstead values have never been checked for correctness.
- Native Python / Rust paths are off until parity is checked.

## Text, graphs, UI, host
- Lexeme-hub join beyond EEG / audio / text. UI item J16 (spec: `docs/RELATIONSHIP_CAPTURE_AUDIT_EEG_WORD_LINKING_AND_ALL_MODALITIES_2026-11-25.md` §8): two panels built (graph query, relationship coverage); open: cell explorer, profile page, gate timeline, composition / bias dashboard, Lexicon view, EEG trial browser, span-out inspector, campaign monitor, acquisition wishlist, per-modality profiles, zero-edge graph list. Per-modality UI renderers beyond code / math / text / image (generic ones show real vs not real).
- Status bar contribution counters need a real statistics source.
- Host: returned analyses are graphed on file links, direct calls (`data.create_graph`) and modality steps (`OZONE_MODALITY_STEPS=1`, off); blueprint creation does not author modality steps yet (walk code not fully audited); the text flow cannot request `GeocodeReferences`.
- Not wired from a linked file because a parameter or signature is not stated: depth Segment / ExtractPlanes, haptic Analyze, control Analyze, biology regulatory network, radar CFAR, MGF / mzML, terrain.

## Decisions only the owner can make
1. When to build; whether and when to push and sync the EU server.
2. A rule for the verdict on a whole code pair when only its pieces were judged.
3. Whether `Method` and field nodes should exist in code graphs.
4. Whether nominating only the nearest / strongest partner at each judged site is enough (other true pairs are never asked).
5. Which databases and engines (licence, size, network access) may be added.

## Data that does not exist yet
- Labelled BCI data. Enough live verdicts, with a held-out set, to train the learners over judgement hits. A recorded real graph per modality fixture folder.
- Real sample files for every reader listed as never checked against a real export.

## Current summary, copied from the open-items list
""", current]
    out.append("\n\n## Leftover cleanup: unreachable old code kept behind honest failures\nKept on purpose until replacements are built and run; then remove after reading each block.\n| file | blocks |\n|---|---|\n")
    out += [f"| `{f}` | {c} |\n" for f, c in sorted(dead.items())]
    out.append("\n## Marker comments in the source (generated: TODO, FIXME, NOT BUILT, STILL OPEN …)\n| where | comment |\n|---|---|\n")
    out += comments
    return "".join(out)


# ───────────────────────────── 08 ─────────────────────────────
def switches():
    known = read("docs/FULL_STATE_2026-12-02.md")
    i = known.find("## 5. Switches")
    table = known[i: known.find("## 6.", i)] if i >= 0 else ""
    first = {}
    for f in rel(glob.glob(f"{ROOT}/src/**/*.rs", recursive=True) + glob.glob(f"{ROOT}/assets/pipelines/**/*.rs", recursive=True)):
        if "/target/" in f:
            continue
        for n, line in enumerate(read(f).split("\n"), 1):
            for name in re.findall(r"\bOZONE_[A-Z0-9_]*[A-Z0-9]\b", line):
                first.setdefault(name, f"{f}:{n}")
    return "# Environment switches\n\n## The ones added or relied on in the recent work\n" + table.split("\n", 1)[-1] + \
        f"\n## Every `OZONE_*` name in the Rust sources ({len(first)}), with where it first appears\n| name | first use |\n|---|---|\n" + "".join(f"| `{k}` | `{v}` |\n" for k, v in sorted(first.items()))


def main():
    os.makedirs(OUT, exist_ok=True)
    head = sh("git", "rev-parse", "--short", "HEAD")
    write("00_START_HERE.md", start_here(head))
    write("01_BUILD_AND_TEST.md", build_and_test())
    write("02_RULES_AND_HOWTO.md", HOWTO)
    write("03_NOT_BUILT_AND_ENGINES.md", not_built())
    write("04_READERS_AND_FORMATS.md", readers())
    write("05_PRODUCERS.md", producers())
    write("06_RESERVED_RELATIONSHIPS.md", reserved())
    write("07_OTHER_EDITS_DECISIONS_DATA.md", other())
    write("08_SWITCHES.md", switches())
    for p in sorted(glob.glob(f"{OUT}/*.md")):
        print(os.path.relpath(p, ROOT), open(p).read().count("\n"), "lines")


if __name__ == "__main__":
    main()
