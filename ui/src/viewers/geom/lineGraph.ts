/**
 * Reader for the IMAGE LINES graph (tools/graph-mcp/extractors/lines.py): `Segment` nodes (x1,y1,x2,y2 in original image pixels), `Chain` nodes that Contain collinear segments,
 * `VanishingPoint` nodes (x,y, supporters, inside_image) reached by `ConnectedTo` edges from their supporting segments. PURE. Nothing is capped: every segment / chain / vanishing
 * point in the file is returned.
 */
export interface LineSegment { id: number; x1: number; y1: number; x2: number; y2: number; chain: number | null; }
export interface VanishingPt { id: number; x: number; y: number; inside: boolean; supporters: number; segments: number[]; }
export interface LineGraph { width: number; height: number; segments: LineSegment[]; chains: { id: number; members: number[] }[]; vanishing: VanishingPt[]; }

export function parseLineGraph(json: any): LineGraph {
  const nodes: any[] = json?.nodes ?? [], edges: any[] = json?.edges ?? [];
  const root = nodes.find((n) => n.node_type === "Image");
  const segs = new Map<number, LineSegment>();
  for (const n of nodes) if (n.node_type === "Segment") { const p = n.properties ?? {}; segs.set(n.node_id, { id: n.node_id, x1: p.x1, y1: p.y1, x2: p.x2, y2: p.y2, chain: null }); }
  const chains: { id: number; members: number[] }[] = [];
  for (const n of nodes) if (n.node_type === "Chain") chains.push({ id: n.node_id, members: [] });
  const chainById = new Map(chains.map((c) => [c.id, c]));
  const vps = new Map<number, VanishingPt>();
  for (const n of nodes) if (n.node_type === "VanishingPoint") { const p = n.properties ?? {}; vps.set(n.node_id, { id: n.node_id, x: p.x, y: p.y, inside: !!p.inside_image, supporters: p.supporters ?? 0, segments: [] }); }
  for (const e of edges) {
    if (e.edge_type === "Contains" && chainById.has(e.from_node) && segs.has(e.to_node)) { chainById.get(e.from_node)!.members.push(e.to_node); segs.get(e.to_node)!.chain = e.from_node; }
    if (e.edge_type === "ConnectedTo" && segs.has(e.from_node) && vps.has(e.to_node)) vps.get(e.to_node)!.segments.push(e.from_node);
  }
  return { width: root?.properties?.width ?? 0, height: root?.properties?.height ?? 0, segments: [...segs.values()], chains, vanishing: [...vps.values()] };
}
