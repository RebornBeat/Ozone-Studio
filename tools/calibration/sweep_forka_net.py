#!/usr/bin/env python3
"""Network file readers: Nmap XML (libnmap), MRT dumps (mrtparse), IPFIX (netflow), Zeek conn.log, Cisco IOS configs.
usage (repo root): ~/ozone-data/refenv/bin/python -I tools/calibration/sweep_forka_net.py"""
import collections, glob, json, os, re, struct, sys, warnings
warnings.filterwarnings("ignore")
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from sweep_lib import R, run
F = f"{R}/formats/network/"
def analyze(data): return run("network", {"type": "Analyze", "data": data, "discover_hosts": True, "map_services": True, "analyze_flows": True, "detect_anomalies": False, "compute_resilience": False})
def line(name, checks):
    bad = [(k, a, b) for k, a, b in checks if a != b]
    print(f"{name:34} {'MATCH ' + ', '.join(f'{k} {a if not isinstance(a, list) else len(a)}' for k, a, b in checks) if not bad else 'DIFFERS ' + str(bad)[:200]}")

from libnmap.parser import NmapParser
for p in sorted(glob.glob(F + "*hosts*.xml")):
    r = analyze({"NmapXML": {"file_path": p}}); ref = NmapParser.parse_fromfile(p)
    if not r.get("success"): print(os.path.basename(p), r.get("error")); continue
    a = r["analysis"]
    mine = sorted((h["ip_addresses"][0], pt["port"], str(pt["protocol"]).lower(), str(pt["state"]).lower().replace("openfiltered", "open|filtered")) for h in a["hosts"] for pt in h["open_ports"])
    theirs = sorted((h.address, s.port, s.protocol, s.state) for h in ref.hosts for s in h.services)
    line(os.path.basename(p), [("hosts", len(a["hosts"]), len(ref.hosts)), ("ports", mine, theirs)])

import mrtparse
for p in sorted(glob.glob(F + "*.mrt")):
    n = collections.Counter(); prefixes = set()
    key = lambda v: list(v.keys())[0] if isinstance(v, dict) else v
    def walk(x, bits=None):
        # every prefix the record states: (prefix, length) pairs, withdrawn ones excluded
        if isinstance(x, dict):
            if "route_distinguisher" in x and "label" in x:
                prefixes.add(f"{x['prefix']}/{x['length'] - 24 * len(x['label']) - 64} rd {x['route_distinguisher']}")
            elif "label" in x and "prefix" in x: prefixes.add(f"{x['prefix']}/{x['length'] - 24 * len(x['label'])}")
            elif "prefix" in x and ("length" in x or "prefix_length" in x): prefixes.add(f"{x['prefix']}/{x.get('prefix_length', x.get('length'))}")
            for k, v in x.items():
                if k not in ("withdrawn_routes",) and not (isinstance(k, str) and k == "value" and key(x.get("type", {0: 0})) == 15): walk(v)
        elif isinstance(x, list):
            for v in x: walk(v)
    for e in mrtparse.Reader(p):
        d = e.data
        if "type" not in d: n["error"] += 1; continue
        t_ = list(d["type"].values())[0]; st = list(d.get("subtype", {"": ""}).values())[0]; n[f"{t_}/{st}"] += 1
        if ("rib_entries" in d or t_ == "TABLE_DUMP") and "prefix" in d: prefixes.add(f"{d['prefix']}/{d.get('prefix_length', d.get('length'))}")
        elif "bgp_message" in d:
            m = d["bgp_message"]; walk(m.get("nlri", []))
            for at in m.get("path_attributes", []):
                if key(at.get("type")) in (14, "14"): walk(at["value"].get("nlri", []))
    r = run("network", {"type": "ReadNetworkConfig", "path": p, "format": "mrt", "project_id": 0})
    if not r.get("success"):
        print(f"{os.path.basename(p):34} reference rib entries {entries} {dict(n)} | ours: {str(r.get('error'))[:150]}"); continue
    q = r.get("query_result") or {}; g = r.get("graph") or {}
    got = {x["cidr"] for x in g.get("nodes", []) if x.get("cidr")}
    if "rib_table-mp" in p:
        # no reference decodes BGP4MP_ENTRY: the same daemon's TABLE_DUMP and TABLE_DUMP_V2 dumps of the same table are the check
        prefixes = set()
        for other in ("openbgpd_rib_table.mrt", "openbgpd_rib_table-v2.mrt"):
            for e in mrtparse.Reader(F + other):
                d = e.data
                if "prefix" in d: prefixes.add(f"{d['prefix']}/{d.get('prefix_length', d.get('length'))}")
        print("   (BGP4MP_ENTRY checked against the table dumps of the same RIB)")
    line(os.path.basename(p), [("prefixes", sorted(got), sorted(prefixes))])
    if got != prefixes: print("     only ours", sorted(got - prefixes)[:6], "| only reference", sorted(prefixes - got)[:6], "| reference record kinds", dict(n))

# IPFIX: walk the messages; the reference decodes each with its templates

# IPFIX: walk the messages by their stated length; the reference decodes each with the templates seen so far
from netflow import parse_packet
p = F + "example_flows.ipfix"
if os.path.exists(p):
    b = open(p, "rb").read(); at = 0; templates = {"netflow": {}, "ipfix": {}}; flows = []; errors = collections.Counter()
    while at + 16 <= len(b):
        n = struct.unpack(">H", b[at + 2:at + 4])[0]
        try:
            pkt = parse_packet(b[at:at + n], templates)
            flows += [f.data for f in pkt.flows]
        except Exception as e: errors[type(e).__name__] += 1
        at += n
    def ip(v):
        import ipaddress
        return str(ipaddress.ip_address(v))
    theirs = []
    for d in flows:
        s = d.get("sourceIPv4Address", d.get("sourceIPv6Address")); t = d.get("destinationIPv4Address", d.get("destinationIPv6Address"))
        if s is None or t is None: continue
        theirs.append((ip(s), ip(t), d.get("sourceTransportPort"), d.get("destinationTransportPort"), d.get("octetDeltaCount", 0), d.get("packetDeltaCount", 0)))
    r = analyze({"NetFlowFile": {"file_path": p, "format": "IPFIX"}})
    if not r.get("success"): print("example_flows.ipfix", r.get("error"), "| reference flows", len(theirs), dict(errors))
    else:
        a = r["analysis"]
        mine = [(f["src_ip"], f["dst_ip"], f.get("src_port"), f.get("dst_port"), f["bytes"], f["packets"]) for f in a["flow_paths"]]
        print("reference decode errors", dict(errors))
        line("example_flows.ipfix", [("flows", len(mine), len(theirs)), ("5 fields and counts", sorted(mine, key=str), sorted(theirs, key=str))])

# Zeek: the first 100 000 rows of a real conn.log (one test file; the reader itself takes any length)
src = F + "zeek_conn.log"
if os.path.exists(src):
    os.makedirs("/tmp/ozone-sweep/zeek", exist_ok=True)
    rows = []
    with open(src) as f, open("/tmp/ozone-sweep/zeek/conn.log", "w") as out:
        n = 0
        for l in f:
            out.write(l)
            if not l.startswith("#"):
                rows.append(l.rstrip("\n").split("\t")); n += 1
                if n == 100000: break
    num = lambda v: 0.0 if v in ("-", "(empty)") else float(v)
    r = analyze({"ZeekLogs": {"log_dir": "/tmp/ozone-sweep/zeek"}})
    if not r.get("success"): print("zeek", r.get("error"))
    else:
        a = r["analysis"]
        line("zeek conn.log (100k rows)", [("flows", a["total_flow_count"], len(rows)), ("bytes", a["total_bytes_captured"], int(sum(num(x[9]) + num(x[10]) for x in rows))),
             ("hosts", a["total_host_count"], len({x[2] for x in rows} | {x[4] for x in rows}))])

from ciscoconfparse2 import CiscoConfParse
for p in sorted(glob.glob(F + "*.cfg")):
    c = CiscoConfParse(p, syntax="ios")
    addrs = [(o.parent.text.split()[-1], o.text.split()[2]) for o in c.find_objects(r"^\s+ip address \d")]
    routes = c.find_objects(r"^ip route ")
    peers = {o.text.split()[1] for o in c.find_objects(r"^\s+neighbor \d+\.\d+\.\d+\.\d+ (remote-as|peer-group)")}
    r = run("network", {"type": "ReadNetworkConfig", "path": p, "format": "cisco_ios", "project_id": 0})
    if not r.get("success"): print(os.path.basename(p), str(r.get("error"))[:200]); continue
    edges = r["graph"]["edges"]; t = collections.Counter(str(e["edge_type"]) for e in edges)
    line(os.path.basename(p), [("interface addresses", t["InSubnet"], len(addrs)), ("static routes", t["RoutedThrough"], len(routes)), ("bgp neighbours", t["BGPPeersWith"], len(peers))])
