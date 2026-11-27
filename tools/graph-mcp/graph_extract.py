#!/usr/bin/env python3
"""Graph extractor dispatcher: graph_extract.py <modality> <path> -> JSON {nodes, edges, summary, analysis} on the last stdout line.
Every extractor traverses the RAW (or near-raw) file in chunks and emits nodes + typed relationships (doctrine 2026-11-18). Edge names are ones the host's fan-out classifier already
knows (src/orchestrator/graph_fanout.rs): Structure = Contains/PartOf, Order = Precedes/Follows/OccursDuring, Spatial = AdjacentTo/Within/Intersects/NearTo/Overlaps/LocatedAt,
Flow = ConnectedTo/Supports/BondedTo/TranslatesTo/Mentions/Defines/DetectedAt/References, Similarity = SimilarTo/CorrelatesWith/RelatesTo. Measured values live in `properties`; there are no
graded scores (an edge is present or absent)."""
import importlib, json, os, sys
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
sys.path.insert(0, os.path.join(HERE, "extractors"))
EXTRACTORS = {
    "code_symbols": ("code_symbols", [".rs", ".json"]),
    "identity_hub": ("identity_hub", [".json"]),
    "evidence_review": ("evidence_review", [".json"]),   # E1 2026-11-26
    "protein_structure": ("protein_structure", [".pdb", ".ent", ".cif", ".mmcif"]),   # 2026-11-26: full structure topology from the native proteomics engine
    "corpus_index": ("corpus_index", [".json"]),
    "eeg_trials": ("eeg_trials", [".json"]),
    "context_cells": ("context_cells", [".jsonl"]), "profile": ("profile", [".json"]), "run_record": ("run_record", [".json"]), "span_events": ("span_events", [".jsonl"]), "speech_links": ("speech_links", [".jsonl"]),
    "phone_profile": ("phone_profile", [".json"]),
    "lexicon_timing": ("lexicon_timing", [".jsonl"]),
    "speech_corpus": ("speech_corpus", [".jsonl"]),
    "mesh": ("mesh", [".obj", ".stl", ".glb", ".gltf", ".ply"]), "pcb": ("pcb", [".kicad_pcb"]), "dna": ("dna", [".fa", ".fasta", ".fna", ".txt"]), "protein": ("protein", [".fa", ".fasta", ".faa"]),
    "phylogeny": ("phylo_graph", [".nwk", ".newick", ".tre", ".tree"]), "expression": ("expr_graph", [".txt"]), "regulatory": ("grn_graph", [".txt", ".tsv", ".csv"]),
    "chemistry": ("chem", [".xyz"]), "kinematics": ("kin", [".urdf"]),
    # LEGACY comparison extractors (2026-11-26): the pre-convergence Python versions, run ONLY when named explicitly; never auto-picked
    "chemistry_legacy": ("chem_legacy", [".xyz"]), "kinematics_legacy": ("kin_legacy", [".urdf"]),
    "pcb_legacy": ("pcb_legacy", [".kicad_pcb"]), "regulatory_legacy": ("grn_graph_legacy", [".txt", ".tsv", ".csv"]), "phylogeny_legacy": ("phylo_graph_legacy", [".nwk", ".newick", ".tre", ".tree"]), "network_legacy": ("net_legacy", [".csv", ".json", ".txt", ".gml"]), "grid_legacy": ("grid_legacy", [".csv", ".npy", ".mat"]), "signal_legacy": ("sigseries_legacy", [".csv", ".npz", ".npy"]), "text_legacy": ("text_legacy", [".txt", ".md"]), "geospatial_legacy": ("geo_legacy", [".geojson", ".json", ".gpx"]), "protein_legacy": ("protein_legacy", [".fa", ".fasta", ".faa"]), "dna_legacy": ("dna_legacy", [".fa", ".fasta", ".fna", ".txt"]), "network": ("net", [".csv", ".json", ".txt", ".gml"]), "geospatial": ("geo", [".geojson", ".json", ".gpx"]),
    "signal": ("sigseries", [".csv", ".npz", ".npy"]), "grid": ("grid", [".csv", ".npy", ".mat"]), "lines": ("lines", [".png", ".jpg", ".jpeg"]), "hue": ("hue", [".png", ".jpg", ".jpeg"]), "text": ("text", [".txt", ".md"]), "code": ("codegraph", [".py", ".rs", ".js", ".mjs", ".ts"]), "math": ("mathdoc", [".math", ".txt"]), "audio": ("audio", [".wav", ".mp3", ".flac", ".ogg", ".m4a"]), "radar": ("radar_graph", [".json"]), "baseline": ("baseline_graph", [".json"]), "video": ("video", [".mp4", ".mkv", ".webm", ".mov", ".avi"]),
}

class G:
    """Tiny graph builder: node ids are 1..n in creation order."""
    def __init__(self): self.nodes, self.edges = [], []
    def node(self, node_type, name, content="", **props):
        self.nodes.append({"node_id": len(self.nodes) + 1, "node_type": node_type, "name": name, "content": content, "properties": props})
        return len(self.nodes)
    def edge(self, a, b, edge_type, **props):
        self.edges.append({"edge_id": len(self.edges) + 1, "from_node": a, "to_node": b, "edge_type": edge_type, "weight": 1.0, "properties": props})
    def out(self, summary, **analysis):
        return {"nodes": self.nodes, "edges": self.edges, "summary": summary, "analysis": analysis}

def main(argv):
    mod, path = argv[1], argv[2]
    name, _ = EXTRACTORS[mod]
    m = importlib.import_module(name)
    print(json.dumps(m.extract(path)))

if __name__ == "__main__":
    main(sys.argv)
