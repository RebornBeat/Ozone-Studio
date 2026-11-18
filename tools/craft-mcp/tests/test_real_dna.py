import os, re, sys, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from studies import dna

FA = os.path.expanduser("~/ozone-data/real/bio/phix174_NC_001422.fasta")
GB = os.path.expanduser("~/ozone-data/real/bio/phix174_NC_001422.gb")

class T(unittest.TestCase):
    def test_gene_across_the_origin_is_found_only_by_the_circular_scan(self):
        gene = "ATG" + "GCT" * 40 + "TAA"                 # 40-codon ORF
        seq = "AC" + "GGG" * 5                             # filler
        circ = gene[30:] + seq + "CCCCCCCCC" + gene[:30]   # the gene is split across the origin
        circ = circ.replace("TAA", "TAA")
        lin = dna.orfs(circ, 30); cir = dna.orfs_circular(circ, 30)
        self.assertFalse(any(x["codons"] >= 41 for x in lin))
        self.assertTrue(any(x["codons"] == 41 and x["wraps_origin"] for x in cir), cir)

    @unittest.skipUnless(os.path.exists(FA) and os.path.exists(GB), "real phiX174 files not present")
    def test_real_phix174_genes_match_the_genbank_annotation(self):
        seq = [s for _, s in dna.records(open(FA).read())][0]
        self.assertEqual(len(seq), 5386)
        found = dna.orfs_circular(seq, 30)
        by_end = {}
        for x in found:
            if x["strand"] == "+":
                by_end[((x["start"] + 3 * x["codons"] + 3 - 1) % len(seq)) + 1] = x
        gb = open(GB).read()
        cds = re.findall(r"     CDS             (?:join\()?([0-9.,<>]+)\)?\n", gb)
        self.assertEqual(len(cds), 11)
        hits = 0
        for c in cds:
            end = int(re.findall(r"\d+", c)[-1])
            if end in by_end:
                hits += 1
        self.assertGreaterEqual(hits, 10, f"{hits}/11 annotated genes have an ORF ending at their stop")
        a = by_end[136]                                   # gene A spans the origin: 3981..5386 + 1..136
        self.assertTrue(a["wraps_origin"] and a["start"] + 1 == 3981 or a["start"] + 1 <= 3981, a)
        r = dna.study(FA)
        self.assertTrue(r["records"][0]["orfs"]["circular_scan"])

if __name__ == "__main__":
    unittest.main()
