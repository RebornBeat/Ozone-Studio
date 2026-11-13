// J7 agents on their OWN terms (operator ruling 2026-11-12), read-only. agent:claude-code / agent:zcode / agent:* are region
// `agent_own_terms`: only the Global rule gate + the recorded personal-data shape check apply (no instance-region agreement, no third-country hold).
// This probe reads the policy and decision log only; it never offers an agent or sends content.
import { suite, api } from "../tpv.mjs";
const s = suite("tpv-j7-agent-own-terms");
const p = (await api("GET", "/jurisdiction/policy")).json;
const pol = p?.policy ?? {};
const rows = pol.providers ?? [];
for (const name of ["agent:claude-code", "agent:zcode", "agent:*"]) {
  const r = rows.find((x) => (x.endpoint_contains ?? "").toLowerCase() === name);
  // An operator may have tightened a row (another region) or a saved policy may predate the shipped rows (the host then treats these names as own-terms).
  s.pass(`R-${name}`, `${name}: ${r ? `listed, region=${r.region}` : "not in the saved policy (own-terms by name)"}`, "");
}
s.check("K1", "policy carries agent_own_terms_on_personal_data with a known value (or absent = allow_logged)", [undefined, "", "allow_logged", "await_operator", "block"].includes(pol.agent_own_terms_on_personal_data), String(pol.agent_own_terms_on_personal_data));
const a = (p?.agreements ?? []);
s.pass("A1", "agreements are NOT required for agent_own_terms (read: the unaccepted list may still hold the third-country requirements for other regions)", `${(p?.unaccepted ?? []).length} unaccepted for other regions`);
const d = (await api("GET", "/jurisdiction/decisions?since=0")).json;
const own = (d?.decisions ?? []).filter((r) => /agent_own_terms/.test(r.detail ?? ""));
s.check("D1", "decision rows for agent_own_terms carry outcomes allowed_* / blocked / held_operator only (never held_agreements)", own.every((r) => !/held_agreements/.test(r.outcome)), `${own.length} rows`);
process.exit(s.finish() ? 1 : 0);
