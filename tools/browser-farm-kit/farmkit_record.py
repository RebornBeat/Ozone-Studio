"""farmkit_record: LEARN A FLOW FROM A PERSON. A human does something once in the live view (create an account, like, follow, post, search ...) while this records it NATIVELY from inside the page:
navigations, clicks, hovers and dwell, special key presses, scrolls, select/checkbox changes, and what the page looked like after each action (dialogs, headings, which inputs appeared, whether a challenge is on screen),
all as structured element descriptors (test id, role, label, id, text, href path), never pixels. From that it condenses the session into steps and drafts a replayable FLOW (see farmkit_flow.py).

HARD LIMITS (enforced twice: in the page script, and again in Python before anything is written):
 * TYPED TEXT IS NEVER RECORDED. Only the field, its kind, how many characters, and the typing rhythm. A password, a code, a phone number, an email, a message: none of them can appear in a recording.
   At replay, text comes from the project's plan or an approved draft, never from a recording.
 * Fields are classed: human_only (password, one-time code, phone, card, ...) / pii (email, name, birthday, username, ...) / plain. human_only fields become HUMAN steps: a replay never fills them.
 * A challenge on screen (CAPTCHA, verification, login wall ...) becomes a HUMAN step (kind from farmkit_challenge); the events inside it are dropped. The recording learns WHERE a person is needed. It does not learn to answer.
 * Page text is not stored: only short labels of the elements acted on, dialog titles (<=120 chars) and the names of the inputs that appeared.
Files are private (dir 0700, files 0600). Pure functions (redact_event, selector_candidates, condense, synthesize_flow, guess_action_class) are unit-tested; Recorder needs a Playwright context. UNRUN (2026-12-25).
"""
import asyncio
import json
import os
import re
import time
from pathlib import Path
from urllib.parse import urlparse

DROP_KEYS = {"value", "text", "val", "typed", "chars", "html", "body", "inner", "content", "clipboard"}   # never allowed on an EVENT
DESC_DROP = DROP_KEYS - {"text"}   # an element descriptor keeps its short visible label (`text`, <=120 chars); a FIELD never has one (dropped below) and never a value
HUMAN_ONLY_RE = re.compile(r"pass(word)?|passwd|otp|one-time|verification|code|token|secret|cvv|cvc|card|ssn|phone|mobile|\btel\b|\bpin\b", re.I)
PII_RE = re.compile(r"e-?mail|name|birth|dob|bday|address|zip|postal|username|handle", re.I)
KEY_NAMES = ("Enter", "Tab", "Escape", "ArrowUp", "ArrowDown", "ArrowLeft", "ArrowRight", "PageDown", "PageUp", "Backspace")

# ---------------------------------------------------------------------------------------------- the page-side recorder (an init script; calls window.__fkRec(json))
RECORDER_JS = r"""(() => {
  if (window.__fkRecOn) return; window.__fkRecOn = true;
  const T0 = Date.now();
  const emit = (e) => { e.at = e.at || Date.now(); e.t = e.at - T0; try { window.__fkRec(JSON.stringify(e)); } catch (_) {} };
  const textLike = (el) => el && (el.tagName === 'TEXTAREA' || el.isContentEditable || (el.tagName === 'INPUT' && !['checkbox', 'radio', 'range', 'file', 'button', 'submit', 'reset', 'image', 'color', 'hidden'].includes((el.type || 'text').toLowerCase())));
  const HUMAN = /pass(word)?|passwd|otp|one-time|verification|code|token|secret|cvv|cvc|card|ssn|phone|mobile|\btel\b|\bpin\b/i;
  const PII = /e-?mail|name|birth|dob|bday|address|zip|postal|username|handle/i;
  const GEN = /^(r-|css-|[a-z]{1,2}\d{3,}|:r[0-9a-z]+:|[0-9a-f]{8,})/i;
  const INTERACTIVE = 'a[href],button,input,select,textarea,summary,label,[role=button],[role=link],[role=tab],[role=menuitem],[role=checkbox],[role=switch],[role=radio],[role=option],[data-testid],[onclick],[contenteditable=true]';
  const clean = (s, n) => String(s || '').replace(/\s+/g, ' ').trim().slice(0, n);
  const isField = (el) => el && (el.tagName === 'INPUT' || el.tagName === 'TEXTAREA' || el.tagName === 'SELECT' || el.isContentEditable);
  const cls = (el) => {
    const t = (el.type || '').toLowerCase(), ac = (el.autocomplete || '').toLowerCase();
    const meta = [el.name, el.id, el.placeholder, el.getAttribute && el.getAttribute('aria-label'), ac].filter(Boolean).join(' ');
    if (t === 'password' || t === 'tel' || /one-time-code|cc-|password/.test(ac) || HUMAN.test(meta)) return 'human_only';
    if (t === 'email' || t === 'date' || /email|username|name|bday|address/.test(ac) || PII.test(meta)) return 'pii';
    return 'plain';
  };
  const labelOf = (el) => {
    if (el.labels && el.labels[0]) { const own = el.tagName === 'SELECT' ? (el.innerText || '') : ''; return clean(own ? el.labels[0].innerText.split(own).join('') : el.labels[0].innerText, 60); }
    return clean(el.getAttribute('aria-label') || el.placeholder || el.name || '', 60);
  };
  const desc = (raw) => {
    const el = raw && raw.closest ? (raw.closest(INTERACTIVE) || raw) : raw;
    if (!el || !el.tagName) return null;
    const r = el.getBoundingClientRect(), field = isField(el);
    const d = { tag: el.tagName.toLowerCase(), role: el.getAttribute('role') || undefined, type: el.type || undefined,
      testid: el.getAttribute('data-testid') || undefined, aria: el.getAttribute('aria-label') ? clean(el.getAttribute('aria-label'), 60) : undefined,
      id: (el.id && !GEN.test(el.id)) ? el.id : undefined, name: el.getAttribute('name') || undefined,
      ph: el.placeholder ? clean(el.placeholder, 40) : undefined, inDialog: !!el.closest('[role=dialog],[aria-modal=true],dialog'),
      box: [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)] };
    if (field) { d.label = labelOf(el); d.cls = cls(el); }
    else { d.text = clean(el.innerText || el.value || el.alt || el.title, 60); }
    if (el.tagName === 'A' && el.getAttribute('href')) { try { d.href = new URL(el.getAttribute('href'), location.href).pathname; } catch (_) {} }
    if (d.text && (d.tag === 'a' || d.tag === 'button')) {
      const same = [...document.querySelectorAll(d.tag)].slice(0, 400).filter(x => clean(x.innerText, 60) === d.text);
      if (same.length > 1) d.nth = same.indexOf(el);
    }
    return d;
  };
  const opts = { capture: true, passive: true };
  // clicks
  document.addEventListener('click', (e) => { const d = desc(e.target); if (d) emit({ k: 'click', d, x: Math.round(e.clientX), y: Math.round(e.clientY), trusted: e.isTrusted }); }, opts);
  // hover with dwell
  let hov = null;
  const endHover = () => { if (hov && Date.now() - hov.t >= 600) emit({ k: 'hover', d: hov.d, dwell: Date.now() - hov.t, at: hov.t }); hov = null; };
  document.addEventListener('mouseover', (e) => { const el = e.target && e.target.closest ? e.target.closest(INTERACTIVE) : null; if (hov && el === hov.el) return; endHover(); if (el) hov = { el, d: desc(el), t: Date.now() }; }, opts);
  document.addEventListener('mouseout', (e) => { if (hov && !hov.el.contains(e.relatedTarget)) endHover(); }, opts);
  // typing: NEVER the text. Only length, rhythm and the field.
  const typing = new Map();
  const flushTyping = (el) => { const s = typing.get(el); if (!s) return; typing.delete(el);
    const len = el.isContentEditable ? (el.textContent || '').length : ((el.value || '').length);
    const n = Math.max(1, s.keys); emit({ k: 'input', d: desc(el), len, keys: s.keys, ms: s.t1 - s.t0, ms_per_char: Math.round((s.t1 - s.t0) / n), at: s.t0 }); };
  document.addEventListener('input', (e) => { const el = e.target.closest ? (e.target.closest('[contenteditable=true]') || e.target) : e.target; if (!textLike(el)) return;
    const s = typing.get(el) || { keys: 0, t0: Date.now(), t1: Date.now(), timer: null }; s.keys += 1; s.t1 = Date.now(); clearTimeout(s.timer); s.timer = setTimeout(() => flushTyping(el), 900); typing.set(el, s); }, opts);
  document.addEventListener('blur', (e) => { if (typing.has(e.target)) flushTyping(e.target); }, true);
  // special keys only
  document.addEventListener('keydown', (e) => { if (!['Enter', 'Tab', 'Escape', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'PageDown', 'PageUp', 'Backspace'].includes(e.key)) return;
    if (e.key === 'Backspace') return; const a = document.activeElement; if (typing.has(a)) flushTyping(a); emit({ k: 'key', key: e.key, d: a && a !== document.body ? desc(a) : null }); }, opts);
  // select / checkbox / radio
  document.addEventListener('change', (e) => { const el = e.target; if (!el || !el.tagName) return; if (!(el.tagName === 'SELECT' || (el.tagName === 'INPUT' && (el.type === 'checkbox' || el.type === 'radio')))) return; const d = desc(el); if (!d) return;
    const out = { k: 'change', d }; if (el.type === 'checkbox' || el.type === 'radio') out.checked = !!el.checked;
    if (el.tagName === 'SELECT' && d.cls === 'plain' && el.selectedOptions[0]) out.opt = clean(el.selectedOptions[0].text, 40);
    emit(out); }, opts);
  document.addEventListener('submit', (e) => { emit({ k: 'submit', d: desc(e.target) }); }, opts);
  document.addEventListener('focusin', (e) => { const el = e.target; if (isField(el)) emit({ k: 'focus', d: desc(el) }); }, opts);
  // scroll, debounced
  let st = null, sy = 0;
  window.addEventListener('scroll', () => { clearTimeout(st); st = setTimeout(() => { const y = Math.round(scrollY); emit({ k: 'scroll', y, dy: y - sy, h: document.documentElement.scrollHeight }); sy = y; }, 400); }, { passive: true, capture: true });
})()"""


# ---------------------------------------------------------------------------------------------- pure helpers (unit-tested)

def classify_field(desc):
    """human_only / pii / plain for a field descriptor (the page script already says; this re-derives it so a bad page script cannot lower the class)."""
    d = desc or {}
    meta = " ".join(str(d.get(k) or "") for k in ("name", "id", "ph", "label", "aria", "type"))
    t = str(d.get("type") or "").lower()
    if t in ("password", "tel") or HUMAN_ONLY_RE.search(meta):
        return "human_only"
    if t in ("email", "date") or PII_RE.search(meta):
        return "pii"
    given = d.get("cls")
    return given if given in ("human_only", "pii") else "plain"


def _clip(v, n=120, drop=DESC_DROP):
    if isinstance(v, str):
        return v[:n]
    if isinstance(v, dict):
        return {k: _clip(x, n, drop) for k, x in v.items() if k not in drop}
    if isinstance(v, list):
        return [_clip(x, n, drop) for x in v[:60]]
    return v


def redact_event(e):
    """Second layer of protection: whatever the page sent, no typed text and no free text leaves this function. Raises ValueError for anything that is not a dict."""
    if not isinstance(e, dict):
        raise ValueError("event must be an object")
    out = {k: _clip(v) for k, v in e.items() if k not in DROP_KEYS}
    d = out.get("d")
    if isinstance(d, dict) and d.get("tag") in ("input", "textarea", "select"):
        d["cls"] = classify_field(d)
        d.pop("text", None)
    if out.get("k") == "key" and out.get("key") not in KEY_NAMES:
        raise ValueError("only special keys may be recorded")
    if out.get("k") == "change" and isinstance(d, dict) and d.get("cls") != "plain":
        out.pop("opt", None)
    return out


def _implicit_role(d):
    tag, t = d.get("tag"), (d.get("type") or "").lower()
    if d.get("role"):
        return d["role"]
    if tag == "a" and d.get("href"):
        return "link"
    if tag == "button" or t in ("button", "submit"):
        return "button"
    if tag == "select":
        return "combobox"
    if t == "checkbox":
        return "checkbox"
    if t == "radio":
        return "radio"
    if tag in ("input", "textarea"):
        return "textbox"
    return None


def selector_candidates(d):
    """Ordered, most stable first: test id, role+name, label/placeholder, id, visible text, href, a plain css fallback. Generated ids/classes were already filtered by the page script."""
    d = d or {}
    scope = "dialog" if d.get("inDialog") else None
    out = []

    def add(by, **kw):
        c = {"by": by, **kw}
        if scope:
            c["scope"] = scope
        if d.get("nth") is not None and by in ("testid", "role", "text"):
            c["nth"] = d["nth"]
        if c not in out:
            out.append(c)

    if d.get("testid"):
        add("testid", value=d["testid"])
    role = _implicit_role(d)
    name = d.get("aria") or d.get("text") or d.get("label")
    if role and name:
        add("role", role=role, name=str(name)[:60])
    if d.get("label") and d.get("tag") in ("input", "textarea", "select"):
        add("label", value=d["label"])
    if d.get("ph"):
        add("placeholder", value=d["ph"])
    if d.get("id"):
        add("id", value=d["id"])
    if d.get("text") and len(d["text"]) <= 40 and d.get("tag") not in ("input", "textarea", "select"):
        add("text", value=d["text"])
    if d.get("href"):
        add("href", value=d["href"])
    if d.get("name") and d.get("tag") in ("input", "textarea", "select"):
        add("css", value=f'{d["tag"]}[name="{d["name"]}"]')
    return out


def _compact(d):
    keep = ("tag", "role", "type", "testid", "aria", "id", "name", "label", "ph", "text", "href", "cls", "inDialog", "nth")
    return {k: d[k] for k in keep if d and d.get(k) not in (None, "", False)}


def _path(url):
    try:
        u = urlparse(url)
        return f"{u.scheme}://{u.netloc}{u.path}"
    except Exception:
        return ""


USER_KINDS = {"click", "input", "key", "change", "submit", "hover", "focus"}
# Challenge kinds where what the person does on the page IS the solving: those events are dropped and replaced by ONE human step. Other blocking kinds (a verification-code page, a login or password field, a
# phone prompt) are NOT windows: their fields are already handled one by one (a code/password/phone field becomes a `sensitive_input` human step) and the plain actions around them are still learned.
WINDOW_KINDS = {"captcha_checkbox", "captcha_image", "captcha_slider", "captcha_press_hold", "captcha_turnstile", "arkose_puzzle", "interstitial_cloudflare", "unknown_challenge",
                "account_unusual_activity", "age_gate"}


def condense(events):
    """Raw events -> ordered steps. Drops mouse noise, merges typing bursts and scroll bursts, marks the startup navigation, turns every blocking-challenge window into ONE human step and drops the events inside it. Pure."""
    evs = sorted((e for e in events if isinstance(e, dict)), key=lambda e: e.get("at", e.get("t", 0)))
    # 1. challenge windows from the state snapshots
    windows, cur = [], None
    for e in evs:
        if e.get("k") != "state":
            continue
        ch = e.get("challenge")
        if ch and ch.get("kind") not in WINDOW_KINDS:
            ch = None  # not a solving-type challenge: it neither opens nor keeps a window open
        if ch and not cur:
            cur = {"kind": ch.get("kind"), "label": ch.get("label"), "provider": ch.get("provider", ""), "t0": e.get("at", 0), "t1": None}
        elif not ch and cur:
            cur["t1"] = e.get("at", 0)
            windows.append(cur)
            cur = None
    if cur:
        windows.append(cur)

    def inside(e):
        a = e.get("at", 0)
        return any(w["t0"] <= a and (w["t1"] is None or a <= w["t1"]) and e.get("k") != "state" for w in windows)

    steps, prev_at, seen_user, pending_hover, win_done = [], None, False, None, set()
    for e in evs:
        k, at = e.get("k"), e.get("at", 0)
        for i, w in enumerate(windows):
            if i not in win_done and at >= w["t0"]:
                win_done.add(i)
                steps.append({"type": "human", "kind": w["kind"], "label": w["label"], "provider": w["provider"], "at": w["t0"], "until": w["t1"]})
        if inside(e):
            continue
        think = None if prev_at is None else max(0, at - prev_at)
        if k == "nav":
            steps.append({"type": "nav", "url": e.get("url"), "startup": not seen_user, "at": at, "think_ms": think})
        elif k == "hover":
            pending_hover = (e.get("d"), e.get("dwell", 0), at)
            seen_user = True
            continue
        elif k == "click":
            seen_user = True
            d = e.get("d") or {}
            step = {"type": "click", "target": _compact(d), "selectors": selector_candidates(d), "think_ms": think, "at": at}
            if pending_hover and _compact(pending_hover[0]) == _compact(d) and at - pending_hover[2] < 3000:
                step["dwell_before_ms"] = pending_hover[1]
            steps.append(step)
        elif k == "input":
            d = e.get("d") or {}
            if d.get("tag") == "select" or str(d.get("type") or "").lower() in ("checkbox", "radio", "range", "file"):
                continue  # not typing (Chrome also fires input events on these)
            seen_user = True
            cls = classify_field(d)
            last = steps[-1] if steps else None
            if last and last.get("type") == "click" and last.get("target") == _compact(d):
                think = last.get("think_ms")  # the click only focused this field: the type step does that itself
                steps.pop()
            if last and last.get("type") == "type" and last.get("target") == _compact(d):
                last["len"] = e.get("len", last.get("len"))
                last["keys"] = last.get("keys", 0) + e.get("keys", 0)
                last["ms"] = last.get("ms", 0) + e.get("ms", 0)
            else:
                steps.append({"type": "type", "target": _compact(d), "selectors": selector_candidates(d), "cls": cls, "len": e.get("len"), "keys": e.get("keys", 0), "ms": e.get("ms", 0), "think_ms": think, "at": at})
            steps[-1]["ms_per_char"] = round(steps[-1]["ms"] / max(1, steps[-1]["keys"]))
            prev_at = at + int(e.get("ms", 0))
            continue
        elif k == "key":
            seen_user = True
            steps.append({"type": "press", "key": e.get("key"), "target": _compact(e.get("d") or {}), "think_ms": think, "at": at})
        elif k == "change":
            d = e.get("d") or {}
            if d.get("tag") == "textarea" or (d.get("tag") == "input" and str(d.get("type") or "text").lower() not in ("checkbox", "radio")):
                continue  # a text box's change event is just it losing focus
            seen_user = True
            if steps and steps[-1].get("type") == "click" and steps[-1].get("target") == _compact(d):
                think = steps[-1].get("think_ms")  # the click only opened/toggled this control: the choose step records it
                steps.pop()
            steps.append({"type": "choose", "target": _compact(d), "selectors": selector_candidates(d), "cls": classify_field(d), "checked": e.get("checked"), "opt": e.get("opt"), "think_ms": think, "at": at})
        elif k == "scroll":
            last = steps[-1] if steps else None
            if last and last.get("type") == "scroll":
                last["dy"] += e.get("dy", 0)
                last["bursts"] += 1
            else:
                steps.append({"type": "scroll", "dy": e.get("dy", 0), "bursts": 1, "at": at})
            continue
        elif k == "state":
            # what the page looked like after the previous action: attach to the last action step as its observed effect
            for s in reversed(steps):
                if s["type"] in ("click", "press", "choose", "type"):
                    s.setdefault("after", {"url": e.get("url"), "dialog": (e.get("dialogs") or [None])[0], "headings": (e.get("headings") or [])[:3], "inputs": e.get("inputs", [])[:6]})
                    break
            continue
        else:
            continue
        prev_at = at
    return steps


# Page kinds a flow may EXPECT to meet because the person went through them while teaching it (login/password/code pages): at replay they are notes, never holds; the flow's own human steps cover the person's part.
# Never expectable: locks, suspensions, rate limits, blocks, and the solving-type challenges (those always stop for a person).
EXPECTABLE_KINDS = {"account_login_required", "login_wall_overlay", "verify_code", "verify_2fa", "verify_phone", "reauth_password", "error_generic"}


def seen_kinds(events):
    """The expectable blocking kinds that appeared on screen while the person taught the flow. Pure."""
    out = set()
    for e in events:
        ch = e.get("challenge") if isinstance(e, dict) and e.get("k") == "state" else None
        if ch and ch.get("kind") in EXPECTABLE_KINDS:
            out.add(ch["kind"])
    return sorted(out)


ACTION_HINTS = (("signup", re.compile(r"sign ?up|create (your )?account|flow/signup", re.I)), ("login", re.compile(r"log ?in|sign ?in|flow/login", re.I)),
                ("post", re.compile(r"tweetbutton|\bpost\b|compose", re.I)), ("reply", re.compile(r"\breply\b", re.I)), ("repost", re.compile(r"retweet|repost", re.I)),
                ("follow", re.compile(r"-follow|\bfollow\b", re.I)), ("like", re.compile(r"\blike\b|favorite", re.I)), ("search", re.compile(r"search", re.I)))


def guess_action_class(steps):
    """A rough label for the flow, from labels, test ids and paths. Used to choose the daily budget at replay; the operator can correct it when approving."""
    hay = " ".join(" ".join(str(v) for v in (s.get("target", {}).get(k) for k in ("testid", "text", "aria", "label", "href")) if v) + " " + str(s.get("url") or "") for s in steps)
    for name, rx in ACTION_HINTS:
        if rx.search(hay):
            return name
    return "browse"


def synthesize_flow(steps, name, platform="", recorded_at="", expected_kinds=()):
    """Steps -> a draft flow. Never approved; typed text is never present; human_only fields and challenges become human steps; startup navigation is dropped; a navigation right after a click becomes that click's
    expectation. `unbound` lists what the operator must supply or map (params for plain text, plan keys for personal data) before replay."""
    flow_steps, unbound, last_click = [], [], None
    after_human = False   # a click straight after a human step is usually part of what the person just did (submit): replay may skip it if the page has moved on
    for s in steps:
        t = s["type"]
        was_human, after_human = after_human, False
        if t == "nav":
            if s.get("startup"):
                continue
            if last_click is not None and s.get("think_ms") is not None and s["think_ms"] < 6000:
                last_click.setdefault("expect", {})["url"] = s["url"]
            else:
                flow_steps.append({"type": "goto", "url": s["url"]})
            continue
        if t == "human":
            flow_steps.append({"type": "human", "kind": s["kind"], "label": s.get("label"), "why": "a challenge or check appeared here"})
            last_click = None
            after_human = True
        elif t == "type":
            label = (s["target"].get("label") or s["target"].get("ph") or s["target"].get("aria") or "field")
            slug = re.sub(r"[^a-z0-9]+", "_", label.lower()).strip("_") or "field"
            if s["cls"] == "human_only":
                flow_steps.append({"type": "human", "kind": "sensitive_input", "label": label, "selectors": s["selectors"], "why": "a password, code, phone number or card is typed by a person, never by a script"})
                after_human = True
            elif s["cls"] == "pii":
                flow_steps.append({"type": "type", "selectors": s["selectors"], "source": {"plan": None, "field": slug}, "len": s.get("len"), "ms_per_char": s.get("ms_per_char"), "think_ms": s.get("think_ms")})
                unbound.append({"step": len(flow_steps) - 1, "needs": "plan key", "field": slug, "label": label})
            else:
                flow_steps.append({"type": "type", "selectors": s["selectors"], "source": {"param": slug}, "len": s.get("len"), "ms_per_char": s.get("ms_per_char"), "think_ms": s.get("think_ms")})
                unbound.append({"step": len(flow_steps) - 1, "needs": "param", "field": slug, "label": label})
            last_click = None
        elif t == "click":
            step = {"type": "click", "selectors": s["selectors"], "think_ms": s.get("think_ms"), "dwell_before_ms": s.get("dwell_before_ms"), "label": s["target"].get("text") or s["target"].get("aria") or s["target"].get("testid")}
            if was_human:
                step["after_human"] = True
            if s.get("after"):
                step["expect"] = {"dialog": (s["after"].get("dialog") or {}).get("text", "")[:80] if isinstance(s["after"].get("dialog"), dict) else None}
                step["expect"] = {k: v for k, v in step["expect"].items() if v}
            flow_steps.append(step)
            last_click = step
        elif t == "choose":
            if s["cls"] == "human_only":
                flow_steps.append({"type": "human", "kind": "sensitive_input", "label": s["target"].get("label") or "choice", "selectors": s["selectors"]})
            elif s["cls"] == "pii":
                flow_steps.append({"type": "choose", "selectors": s["selectors"], "source": {"plan": None, "field": (s["target"].get("label") or "choice").lower().replace(" ", "_")}})
                unbound.append({"step": len(flow_steps) - 1, "needs": "plan key", "field": s["target"].get("label"), "label": s["target"].get("label")})
            else:
                flow_steps.append({"type": "choose", "selectors": s["selectors"], "checked": s.get("checked"), "option": s.get("opt")})
            last_click = None
        elif t == "press":
            flow_steps.append({"type": "press", "key": s["key"], "think_ms": s.get("think_ms")})
        elif t == "scroll":
            if abs(s.get("dy", 0)) > 80:
                flow_steps.append({"type": "scroll", "dy": s["dy"]})
    return {"name": name, "platform": platform, "recorded_at": recorded_at, "action_class": guess_action_class(steps), "expected_kinds": sorted(set(expected_kinds) & EXPECTABLE_KINDS), "steps": flow_steps, "unbound": unbound,
            "approved": False, "note": "DRAFT from a human demonstration. No typed text is stored. Review, bind the unbound fields, then `fxi.py flow approve`."}


# ---------------------------------------------------------------------------------------------- the recorder (needs a Playwright context)

class Recorder:
    """Attach to a Playwright BrowserContext; the person works in the live view; stop() writes events.jsonl, steps.json and flow.draft.json under out_dir."""

    def __init__(self, context, out_dir, name, classify=None, snap_js=None, platform=""):
        self.context, self.name, self.platform = context, name, platform
        self.dir = Path(out_dir) / name
        self.events = []
        self.active = False
        self.t0 = time.time()
        self._classify, self._snap_js = classify, snap_js
        self._snap_task = None
        self._fh = None

    def _write(self, e):
        self.events.append(e)
        if self._fh:
            self._fh.write(json.dumps(e) + "\n")
            self._fh.flush()

    async def _on_binding(self, source, payload):
        if not self.active:
            return
        try:
            e = redact_event(json.loads(payload))
        except Exception:
            return
        self._write(e)
        if e.get("k") in ("click", "key", "change", "submit"):
            self._schedule_state(source.get("page") if isinstance(source, dict) else getattr(source, "page", None))

    def _schedule_state(self, page):
        if page is None or self._snap_js is None:
            return
        if self._snap_task and not self._snap_task.done():
            self._snap_task.cancel()
        self._snap_task = asyncio.ensure_future(self._state_after(page))

    async def _state_after(self, page):
        try:
            await asyncio.sleep(0.8)
            snap = await page.evaluate(self._snap_js)
            finding = self._classify(snap) if self._classify else None
            ch = {"kind": finding["kind"], "label": finding["label"], "provider": finding.get("provider", "")} if finding and finding.get("blocking") else None
            self._write({"k": "state", "at": int(time.time() * 1000), "url": _path(snap.get("url", "")), "title": str(snap.get("title", ""))[:80],
                         "dialogs": [{"text": str(d.get("text", ""))[:120], "buttons": [str(b)[:30] for b in d.get("buttons", [])[:5]]} for d in snap.get("dialogs", [])[:2]],
                         "headings": [str(h)[:80] for h in snap.get("headings", [])[:4]],
                         "inputs": [{"type": i.get("type"), "name": i.get("name"), "ph": str(i.get("ph", ""))[:30]} for i in snap.get("inputs", [])[:8]], "challenge": ch})
        except Exception:
            pass

    def _on_nav(self, frame):
        try:
            if frame == frame.page.main_frame and self.active:
                self._write({"k": "nav", "at": int(time.time() * 1000), "url": _path(frame.url)})
                self._schedule_state(frame.page)
        except Exception:
            pass

    def _on_page(self, page):
        page.on("framenavigated", self._on_nav)

    async def start(self):
        self.dir.mkdir(parents=True, exist_ok=True)
        os.chmod(self.dir, 0o700)
        fh = open(self.dir / "events.jsonl", "a", encoding="utf-8")
        os.chmod(self.dir / "events.jsonl", 0o600)
        self._fh = fh
        self.active = True
        # A page binding can be registered ONCE per browser context, and the worker reloads this module on every command, so the binding lives on the context object and is simply re-pointed at the current recorder.
        holder = getattr(self.context, "_fk_rec_holder", None)
        if holder is None:
            holder = {"rec": None}

            async def dispatch(source, payload):
                r = holder.get("rec")
                if r is not None:
                    await r._on_binding(source, payload)
            await self.context.expose_binding("__fkRec", dispatch)
            await self.context.add_init_script(RECORDER_JS)
            self.context._fk_rec_holder = holder
        holder["rec"] = self
        self._holder = holder
        for p in self.context.pages:
            self._on_page(p)
            try:
                await p.evaluate(RECORDER_JS)
            except Exception:
                pass
        self.context.on("page", self._on_page)

    async def stop(self):
        self.active = False
        if getattr(self, "_holder", None) and self._holder.get("rec") is self:
            self._holder["rec"] = None
        try:
            self.context.remove_listener("page", self._on_page)
        except Exception:
            pass
        if self._snap_task:
            self._snap_task.cancel()
        if self._fh:
            self._fh.close()
        steps = condense(self.events)
        flow = synthesize_flow(steps, self.name, self.platform, time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), seen_kinds(self.events))
        for fname, obj in (("steps.json", steps), ("flow.draft.json", flow)):
            p = self.dir / fname
            p.write_text(json.dumps(obj, indent=2))
            os.chmod(p, 0o600)
        return {"events": len(self.events), "steps": len(steps), "flow_steps": len(flow["steps"]), "human_steps": sum(1 for s in flow["steps"] if s["type"] == "human"),
                "unbound": len(flow["unbound"]), "action_class": flow["action_class"], "dir": str(self.dir)}
