/**
 * Parse the STUDY containers the tools record into the graph (tools/shared/study_record.mjs): name `Study[<kind>]: <subject>`, topics = readable sentences +
 * `study:<kind>` / `subject:<name>` / `modality:<m>` / one `metrics:{…}` line (compact JSON, truncated at 2000 chars by the recorder — so `metrics` is only present
 * when the JSON survived whole). PURE: takes the container JSON, returns a small view-model.
 */
export interface StudyView {
  id: number;
  kind: string;
  subject: string;
  modality: string;
  /** the readable sentences (everything that is not a study:/subject:/modality:/metrics: marker line) */
  summary: string[];
  /** parsed metrics when the line was complete JSON, else null */
  metrics: any | null;
  metricsTruncated: boolean;
  /** the container's edges (study → subject file, study ↔ sibling studies …): the graph's cross-modality links */
  relationships: { target_id: number; relation_type: string }[];
}

export function parseStudyContainer(id: number, container: any): StudyView | null {
  const meta = container?.local_state?.metadata;
  const name: string = meta?.name ?? "";
  const m = /^Study\[([^\]]+)\]:\s*(.*)$/.exec(name);
  if (!m) return null;
  const topics: string[] = container?.local_state?.context?.topics ?? [];
  const summary: string[] = [];
  let metrics: any = null;
  let truncated = false;
  let modality = "";
  for (const t of topics) {
    if (t.startsWith("metrics:")) {
      try { metrics = JSON.parse(t.slice(8)); } catch { truncated = true; }
    } else if (t.startsWith("modality:")) modality = t.slice(9);
    else if (t.startsWith("study:") || t.startsWith("subject:")) continue;
    else summary.push(t);
  }
  const relationships = ((container?.local_state?.context?.relationships ?? []) as any[]).map((r) => ({ target_id: r.target_id, relation_type: String(r.relation_type) }));
  return { id, kind: m[1], subject: m[2], modality, summary, metrics, metricsTruncated: truncated, relationships };
}
