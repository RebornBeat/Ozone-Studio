#!/usr/bin/env python3
"""The installed detector (tools/visual-mcp: yolov8n.pt, confidence 0.25 as the tool's script runs it) against COCO's labels on the
50 held images: a box counts when the class is the same and the overlap (IoU) is at least 0.5; each labelled object is matched once.
usage (repo root): tools/visual-mcp/.venv/bin/python -I tools/calibration/sweep_detector.py"""
import collections, json, os
from ultralytics import YOLO
R = os.path.expanduser("~/ozone-data/real/vision/coco50")
d = json.load(open(R + "/instances_val2017_50.json"))
names = {c["id"]: c["name"] for c in d["categories"]}
truth = collections.defaultdict(list)
for a in d["annotations"]:
    if not a.get("iscrowd"):
        x, y, w, h = a["bbox"]; truth[a["image_id"]].append((names[a["category_id"]], (x, y, x + w, y + h)))
def iou(a, b):
    ix = max(0, min(a[2], b[2]) - max(a[0], b[0])); iy = max(0, min(a[3], b[3]) - max(a[1], b[1])); i = ix * iy
    u = (a[2]-a[0])*(a[3]-a[1]) + (b[2]-b[0])*(b[3]-b[1]) - i
    return i / u if u > 0 else 0.0
model = YOLO("tools/visual-mcp/yolov8n.pt")
hit = found = total = 0
for im in d["images"]:
    r = model.predict(f"{R}/images/{im['file_name']}", conf=0.25, verbose=False)[0]
    boxes = sorted(((float(b.conf), r.names[int(b.cls)], b.xyxy[0].tolist()) for b in r.boxes), reverse=True)
    free = list(truth[im["id"]]); total += len(free); found += len(boxes)
    for _, name, box in boxes:
        best = max(((iou(box, t[1]), k) for k, t in enumerate(free) if t[0] == name), default=(0, None))
        if best[0] >= 0.5: hit += 1; free.pop(best[1])
print(f"images {len(d['images'])} | labelled objects {total} | boxes reported {found} | correct {hit} | of reported correct {100*hit/max(found,1):.0f} % | of labelled found {100*hit/max(total,1):.0f} %")
