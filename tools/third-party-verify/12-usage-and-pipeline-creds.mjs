// 12 opt-in usage limits + per-pipeline scoped credentials (operator 2026-11-13), read-only.
// Usage limits: NONE is established by default (empty = unlimited). This probe only reads the state; it never sets a limit.
// Pipeline credentials: GET /pipelines/credentials lists which pipelines hold one (never a token or hash).
import { suite, api } from "./tpv.mjs";
const s = suite("tpv-12-usage-and-pipeline-creds");
const u = (await api("GET", "/usage/limits")).json;
s.check("U1", "GET /usage/limits answers with a state", u?.success === true && !!u?.state, JSON.stringify(u ?? {}).slice(0, 80));
s.check("U2", "rules are consistent with any_established", (u?.state?.rules ?? []).length > 0 === !!u?.state?.any_established, "");
s.pass("U3", `any limit established: ${u?.state?.any_established ? "yes (operator-set)" : "no (default: unlimited)"}`, "");
const c = (await api("GET", "/pipelines/credentials")).json;
s.check("C1", "GET /pipelines/credentials answers", c?.success === true && Array.isArray(c?.credentials), "");
s.check("C2", "no listing row carries a token or hash", (c?.credentials ?? []).every((r) => !("token" in r) && !("token_hash" in r)), "");
process.exit(s.finish() ? 1 : 0);
