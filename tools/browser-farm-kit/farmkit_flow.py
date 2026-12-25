"""farmkit_flow: REPLAY a flow that farmkit_record learned from a person, carefully. A flow is data (steps with ordered selector candidates), never code. Rules, all enforced here:
 * Only an APPROVED flow runs (approved, approved_by == "operator", approved_at). The recorder and the assistant can only write drafts.
 * Typed text never comes from the recording (it holds none): every type/choose step is bound at run time from a named PARAM or from the project's PLAN; an unbound step refuses the whole run before anything is touched.
 * Human steps (CAPTCHA/verification kinds, and password / one-time-code / phone / card fields) are never performed: the run stops, tells the person, waits, and continues after they finish (explicit resume).
 * Flows of class `signup` and `login` are LEARNING material only: they are never replayed. (Account creation uses the project's walkthrough, which fills only non-sensitive fields and then hands over.)
 * Budget classes (post, reply, follow, like, repost) spend the project's daily budget once per run; navigation only to allowed hosts; every step is followed by the challenge guard; pacing comes from the recorded
   think times (clamped), so a replay moves at a human's pace and not faster.
Pure functions (validate_flow, bind_values, locator_spec, quote) are unit-tested; run_flow needs a Playwright page and the project's FX object. UNRUN (2026-12-25).
"""
import asyncio
import random
import re

STEP_TYPES = {"goto", "click", "type", "choose", "press", "scroll", "human"}
EXPECTABLE = {"account_login_required", "login_wall_overlay", "verify_code", "verify_2fa", "verify_phone", "reauth_password", "error_generic"}   # same set as farmkit_record.EXPECTABLE_KINDS
NEVER_REPLAY = {"signup", "login"}
BUDGET_CLASSES = {"post": "post", "reply": "reply", "follow": "follow", "like": "like", "repost": "repost"}
BY_KINDS = {"testid", "role", "label", "placeholder", "id", "text", "href", "css"}
KEYS = {"Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageDown", "PageUp"}


def quote(v):
    """Escape a value for use inside a double-quoted CSS attribute selector."""
    return str(v).replace("\\", "\\\\").replace('"', '\\"')


def locator_spec(sel):
    """How a selector candidate becomes a Playwright call: (method, args, kwargs). Pure so it can be tested without a browser."""
    by = sel.get("by")
    if by not in BY_KINDS:
        raise ValueError(f"unknown selector kind {by!r}")
    if by == "testid":
        return "locator", (f'[data-testid="{quote(sel["value"])}"]',), {}
    if by == "role":
        return "get_by_role", (sel["role"],), {"name": sel.get("name", "")}
    if by == "label":
        return "get_by_label", (sel["value"],), {}
    if by == "placeholder":
        return "get_by_placeholder", (sel["value"],), {}
    if by == "id":
        return "locator", (f'[id="{quote(sel["value"])}"]',), {}
    if by == "text":
        return "get_by_text", (sel["value"],), {"exact": True}
    if by == "href":
        return "locator", (f'a[href="{quote(sel["value"])}"]',), {}
    return "locator", (sel["value"],), {}


def is_approved(flow):
    return bool(flow.get("approved") and flow.get("approved_by") == "operator" and flow.get("approved_at"))


def validate_flow(flow, url_allowed=None):
    """A list of problems (empty = runnable shape). Does not check approval or bindings."""
    bad = []
    if not isinstance(flow, dict) or not isinstance(flow.get("steps"), list) or not flow["steps"]:
        return ["flow has no steps"]
    if flow.get("action_class") in NEVER_REPLAY:
        bad.append(f"action class '{flow['action_class']}' is for learning only and is never replayed")
    for k_ in flow.get("expected_kinds", []):
        if k_ not in EXPECTABLE:
            bad.append(f"expected kind {k_!r} may not be expected (only login/verification/error pages learned from a person can be)")
    for i, s in enumerate(flow["steps"]):
        t = s.get("type")
        if t not in STEP_TYPES:
            bad.append(f"step {i}: unknown type {t!r}")
            continue
        if t == "goto" and url_allowed and not url_allowed(s.get("url", "")):
            bad.append(f"step {i}: goto {str(s.get('url'))[:60]} is not on the host allowlist")
        if t in ("click", "type", "choose"):
            sels = s.get("selectors")
            if not sels:
                bad.append(f"step {i}: {t} has no selector candidates")
            else:
                for c in sels:
                    if c.get("by") not in BY_KINDS:
                        bad.append(f"step {i}: bad selector kind {c.get('by')!r}")
        if t == "type":
            src = s.get("source") or {}
            if "text" in s or "value" in s:
                bad.append(f"step {i}: a type step must not carry literal text")
            if not ("param" in src or "plan" in src):
                bad.append(f"step {i}: type step has no source (param or plan)")
        if t == "press" and s.get("key") not in KEYS:
            bad.append(f"step {i}: key {s.get('key')!r} is not allowed")
    return bad


def bind_values(flow, params=None, plan=None):
    """{step_index: text} for every type step (and plan-sourced choose step); raises ValueError naming every missing binding, so nothing runs with a gap. `plan` fields: a type step's source is
    {"param": name} (params[name]) or {"plan": key_or_None, "field": slug} (plan[key]; an unmapped plan source (key None) is refused: the operator maps it when approving)."""
    params, plan, out, missing = params or {}, plan or {}, {}, []
    for i, s in enumerate(flow.get("steps", [])):
        if s.get("type") not in ("type", "choose"):
            continue
        src = s.get("source")
        if not src:
            continue
        if "param" in src:
            v = params.get(src["param"])
            label = f"param '{src['param']}'"
        else:
            key = src.get("plan")
            v = plan.get(key) if key else None
            label = f"plan key '{key}'" if key else f"UNMAPPED plan field '{src.get('field')}'"
        if v is None or str(v) == "":
            missing.append(f"step {i}: {label}")
        else:
            out[i] = str(v)
    if missing:
        raise ValueError("cannot run, nothing was touched. Missing: " + "; ".join(missing))
    return out


def field_needs_person(present, length):
    """Does a `sensitive_input` human step still need a person? Only if its field is on the page and still empty: a field that is gone (the page moved on) or already filled has nothing left to wait for. Pure."""
    return bool(present) and not (isinstance(length, int) and length > 0)


def pace(step, lo=0.4, hi=8.0):
    """Seconds to think before a step: the recorded think time with spread, clamped. Never faster than a person did it."""
    ms = step.get("think_ms")
    base = (ms / 1000.0) if isinstance(ms, (int, float)) and ms > 0 else 1.2
    return max(lo, min(hi, base * random.uniform(0.8, 1.35)))


async def locate(page, selectors, timeout_ms=8000):
    """First selector candidate that finds a visible element (waiting up to timeout_ms in total). Returns (locator, candidate) or (None, None)."""
    deadline = asyncio.get_event_loop().time() + timeout_ms / 1000.0
    while True:
        for sel in selectors:
            try:
                scope = page.locator('[role="dialog"],[aria-modal="true"],dialog').last if sel.get("scope") == "dialog" else page
                method, args, kwargs = locator_spec(sel)
                loc = getattr(scope, method)(*args, **kwargs)
                n = await loc.count()
                if not n:
                    continue
                idx = sel.get("nth")
                loc = loc.nth(idx) if isinstance(idx, int) and idx < n else loc.first
                if await loc.is_visible():
                    return loc, sel
            except Exception:
                continue
        if asyncio.get_event_loop().time() >= deadline:
            return None, None
        await asyncio.sleep(0.4)


async def run_flow(fx, page, flow, params=None, plan=None, goto=None, url_allowed=None, strict=False):
    """Run an approved, fully bound flow at a human's pace. `goto(fx, page, url, where)` is the project's guarded navigation. Returns a report; raises ValueError before touching anything if the flow
    is not approved, not valid or not fully bound; the challenge guard may raise the project's SessionEnd."""
    if not is_approved(flow):
        raise ValueError("flow is not approved by the operator (fxi.py flow approve)")
    problems = validate_flow(flow, url_allowed)
    if problems:
        raise ValueError("invalid flow: " + "; ".join(problems[:6]))
    values = bind_values(flow, params, plan)
    cls = flow.get("action_class", "browse")
    if cls in BUDGET_CLASSES and not fx.budget_take(BUDGET_CLASSES[cls]):
        raise ValueError(f"the daily budget for '{cls}' is used up (with warm-up caps)")
    fx.expected_kinds = set(getattr(fx, "expected_kinds", set())) | set(flow.get("expected_kinds", []))   # pages the teacher went through are notes, not holds
    humans = sum(1 for s in flow["steps"] if s["type"] == "human")
    fx.max_holds = max(getattr(fx, "max_holds", 1), 1 + humans)
    report = {"flow": flow.get("name"), "class": cls, "done": 0, "mismatches": [], "human_holds": 0, "skipped_human": 0}
    for i, s in enumerate(flow["steps"]):
        t = s["type"]
        await asyncio.sleep(pace(s) if t != "human" else 0.3)
        if t == "goto":
            await goto(fx, page, s["url"], f"flow {flow.get('name')} step {i}")
        elif t == "human":
            kind = s.get("kind", "verification")
            if kind == "sensitive_input" and s.get("selectors"):
                loc, _ = await locate(page, s["selectors"], timeout_ms=1500)
                length = None
                if loc is not None:
                    try:
                        length = await loc.evaluate("e => ((e.value !== undefined ? e.value : e.textContent) || '').length")
                    except Exception:
                        length = None
                if not field_needs_person(loc is not None, length):
                    report["skipped_human"] += 1
                    continue
            if kind != "sensitive_input":  # a challenge only needs a person if it is actually on screen now
                f = await fx.identify(page, save_sample=False)
                if not (f and f.get("blocking")):
                    report["skipped_human"] += 1
                    continue
            report["human_holds"] += 1
            until = None
            if kind == "sensitive_input" and s.get("selectors"):
                async def until(sel=s["selectors"]):  # the person typed it and the page moved on: the field is gone
                    loc_, _ = await locate(page, sel, timeout_ms=300)
                    return loc_ is None
            await fx.hold_for_operator(page, kind, f"flow {flow.get('name')} step {i}: {s.get('label') or s.get('why') or kind}", auto_clear=False, until=until)
        elif t in ("click", "type", "choose"):
            loc, used = await locate(page, s["selectors"], timeout_ms=2500 if s.get("after_human") else 8000)
            if loc is None and s.get("after_human"):
                report["skipped_after_human"] = report.get("skipped_after_human", 0) + 1  # the person already did it (submitted) and the page moved on
                report["done"] += 1
                continue
            if loc is None:
                raise RuntimeError(f"flow {flow.get('name')} step {i}: no selector candidate found an element ({len(s['selectors'])} tried): the page differs from the recording")
            if t == "click":
                if s.get("dwell_before_ms"):
                    await asyncio.sleep(max(0.3, min(2.5, s["dwell_before_ms"] / 1000.0)))
                await fx.click(page, loc)
            elif t == "type":
                await fx.focus_field(page, loc)
                await fx.type_text(page, values[i])
            else:
                tag = await loc.evaluate("e => e.tagName.toLowerCase() + ':' + (e.type || '')")
                if tag.startswith("select"):
                    await loc.select_option(label=values.get(i) or s.get("option"))
                else:
                    want = s.get("checked")
                    if want is not None and bool(await loc.is_checked()) != bool(want):
                        await fx.click(page, loc)
        elif t == "press":
            await page.keyboard.press(s["key"])
            await fx.guard(page, f"flow step {i} key")
        elif t == "scroll":
            await fx.scroll_read(page, max(1, min(6, abs(int(s.get("dy", 500))) // 500)))
        exp = s.get("expect") or {}
        if exp.get("url"):
            await asyncio.sleep(1.0)
            if exp["url"].split("?")[0].rstrip("/") not in page.url.split("?")[0].rstrip("/"):
                report["mismatches"].append({"step": i, "expected_url": exp["url"], "got": page.url.split("?")[0]})
        report["done"] += 1
        if report["mismatches"] and strict:
            break
    return report
