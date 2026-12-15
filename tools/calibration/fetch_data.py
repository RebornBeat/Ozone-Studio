#!/usr/bin/env python3
"""The list of test files still needed (by open item). Writes [url, target, md5|sha256] rows for tools/calibration/fetch_data.mjs.
usage: python3 -I tools/calibration/fetch_data.py <list.json>"""
import csv, json, os, re, sys, urllib.request
R = os.path.expanduser("~/ozone-data/real"); F = R + "/formats"
def get(u, raw=False):
    with urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "data-fetch"}), timeout=120) as r:
        return r.read() if raw else json.load(r)
rows = []
def add(url, target, **sums):
    if not os.path.exists(target): rows.append({"url": url, "to": target, **sums})
def tree(repo, branch, pred, into, strip=""):
    for x in get(f"https://api.github.com/repos/{repo}/git/trees/{branch}?recursive=1")["tree"]:
        p = x["path"]
        if x["type"] == "blob" and pred(p.lower()):
            add(f"https://raw.githubusercontent.com/{repo}/{branch}/{urllib.parse.quote(p)}", f"{into}/{p[len(strip):] if p.startswith(strip) else p}")
import urllib.parse

tree("mne-tools/mne-testing-data", "master", lambda p: "brainvision/" in p and ("analyzer" in p or "vamp" in p), F + "/eeg", "Brainvision/")
tree("PointCloudLibrary/pcl", "master", lambda p: p.startswith("test/") and p.endswith(".pcd"), F + "/pcl")
tree("mikedh/trimesh", "main", lambda p: p.endswith(".xyz"), F + "/xyz", "models/")
tree("asmaloney/libE57Format-test-data", "main", lambda p: p.endswith(".e57"), F + "/e57")
tree("valschmidt/kmall", "master", lambda p: p.endswith(".kmall"), F + "/sonar", "data/")
tree("equinor/segyio", "main", lambda p: p.startswith("test-data/") and p.endswith((".sgy", ".segy")), F + "/segy", "test-data/")
tree("OSGeo/gdal", "master", lambda p: p.startswith("autotest/") and p.endswith((".gpkg", ".nc", ".tif", ".asc", ".dem")), F + "/gdal")
tree("HUPO-PSI/mzIdentML", "master", lambda p: p.startswith("examples/") and p.endswith(".mzid"), F + "/mzid", "examples/")
tree("leondz/emerging_entities_17", "master", lambda p: p.endswith((".conll", ".annotated")), F + "/text")
for n in ("Sample00", "Sample01"): add(f"https://www.c3d.org/data/{n}.zip", f"{F}/c3d/{n}.zip")
add("https://github.com/karolpiczak/ESC-50/archive/master.zip", R + "/sound_events/ESC-50-master.zip")
add("https://s3.amazonaws.com/images.cocodataset.org/zips/val2017.zip", R + "/vision/coco_val2017.zip")
add("https://s3.amazonaws.com/images.cocodataset.org/annotations/annotations_trainval2017.zip", R + "/vision/coco_annotations_trainval2017.zip")
add("https://cf.10xgenomics.com/samples/cell/pbmc3k/pbmc3k_filtered_gene_bc_matrices.tar.gz", F + "/biology/pbmc3k_filtered_gene_bc_matrices.tar.gz")
# every subject's motor runs, with the publisher's checksums
base = "https://physionet.org/files/eegmmidb/1.0.0/"
for line in get(base + "SHA256SUMS.txt", raw=True).decode().splitlines():
    h, p = line.split()
    if re.search(r"S\d{3}R(04|06|08|10|12|14)\.edf$", p): add(base + p, f"{R}/bci/eegmmidb_{os.path.basename(p)}", expected_sha256=h)
# radar: one recording for every condition not yet held (chosen by condition, never by size)
rec = get("https://zenodo.org/api/records/23762780"); files = {f["key"]: f for f in rec["files"]}
table = list(csv.DictReader(open(R + "/radar/recordings.csv")))
cond = lambda r: (r["activity"], r["protocol_position"].split()[0] if r["protocol_position"] else "", r["persons_in_scene"], r["set"])
held = {cond(r) for r in table if os.path.exists(f"{R}/radar/{r['recording_id']}.zip")}
for r in table:
    k = cond(r); name = r["recording_id"] + ".zip"
    if k not in held and name in files:
        held.add(k); add(f"https://zenodo.org/records/23762780/files/{name}", f"{R}/radar/{name}", expected_md5=files[name]["checksum"].split(":")[1])
for name in ("reference_set2.zip",):
    if name in files: add(f"https://zenodo.org/records/23762780/files/{name}", f"{R}/radar/{name}", expected_md5=files[name]["checksum"].split(":")[1])
json.dump(rows, open(sys.argv[1], "w"), indent=1)
import collections
print(len(rows), "files |", collections.Counter(x["to"].replace(R + "/", "").split("/")[0 if "/formats/" not in x["to"] else 1] for x in rows))
