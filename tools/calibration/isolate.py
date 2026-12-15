"""Measuring runs never write into the live data folder. Pipelines read the folder from more than one variable, so every one is set."""
import os
ROOT = "/tmp/ozone-sweep"
os.makedirs(ROOT + "/consciousness", exist_ok=True)
for name, sub in (("OZONE_ZSEI_DATA_DIR", ""), ("OZONE_ZSEI_PATH", ""), ("OZONE_DATA_PATH", ""), ("OZONE_TASK_PATH", "/tasks"), ("OZONE_CONSCIOUSNESS_PATH", "/consciousness")):
    os.environ[name] = ROOT + sub
os.environ.pop("OZONE_HOST_URL", None)
