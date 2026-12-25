"""farmkit_browse: a short, natural READING session for a persona's own browser: a few sites from a list the OPERATOR chooses, read at a human pace (dwell, scroll, maybe follow a headline on the same site), so the profile has an
ordinary browsing history around the work it does. It replaces the farm's accidental random startup visit with something deliberate and bounded.

What it will do: open pages, wait, scroll, and follow at most 2 plain text links per site that stay on the same site.
What it will NEVER do (enforced in code, and covered by tests): click an ad or sponsored link, submit a form, log in, download a file, buy or add anything, open another site from a link, interact with media, or visit the same
site twice in a day. It is not a traffic tool: each site is visited at most once a day per profile, a list needs at least 6 different sites to be used for anything beyond a test, and it never aims at one page.
Pure helpers (validate_sites, plan_session, safe_link, host_of) are unit-tested; run_session needs a page and the project's guarded goto. UNRUN (2026-12-25).
"""
import asyncio
import re
from urllib.parse import urljoin, urlparse

MIN_SITES_FOR_USE = 6
MAX_SITES_PER_SESSION = 4
MAX_FOLLOW_PER_SITE = 2
BAD_LINK = re.compile(r"log ?in|sign ?in|sign ?up|register|account|cart|checkout|basket|buy|shop|download|subscribe|newsletter|donate|share|print|redirect|affiliate|sponsor|advert|/ads?/|track|click|promo|javascript:|mailto:|tel:", re.I)
FILE_EXT = re.compile(r"\.(pdf|zip|rar|7z|exe|dmg|apk|msi|iso|torrent|mp3|mp4|mov|avi|doc|docx|xls|xlsx|ppt|pptx)(\?|$)", re.I)
CONSENT_BUTTONS = ("Reject all", "Reject", "Decline", "Necessary only", "Only necessary", "No thanks", "Not now", "Close")


def host_of(url):
    return (urlparse(url).hostname or "").lower().lstrip(".")


def validate_sites(sites, min_hosts=MIN_SITES_FOR_USE):
    """Problems with an operator's site list (empty = fine). Needs https URLs (http only for loopback tests), no duplicates of a host, and enough DIFFERENT hosts."""
    bad = []
    if not isinstance(sites, list) or not sites:
        return ["the site list is empty"]
    hosts = []
    for i, s in enumerate(sites):
        url = (s or {}).get("url", "") if isinstance(s, dict) else ""
        u = urlparse(url)
        h = host_of(url)
        if not h or u.scheme not in ("https", "http") or (u.scheme == "http" and h not in ("127.0.0.1", "localhost")):
            bad.append(f"site {i}: {url!r} must be an https URL")
            continue
        if h in hosts:
            bad.append(f"site {i}: host {h} is listed twice (each site is visited at most once a day)")
        hosts.append(h)
    if len(set(hosts)) < min_hosts:
        bad.append(f"only {len(set(hosts))} different sites: at least {min_hosts} are needed so no single site is the target of this")
    return bad


def plan_session(sites, visited_today, rng, max_sites=MAX_SITES_PER_SESSION):
    """A session of 2..max_sites sites the profile has NOT visited today (each host once a day), each with a reading time, a number of scrolls and 0-2 same-site links to follow. [] when nothing is left today. Pure given rng."""
    left = [s for s in sites if host_of(s["url"]) not in set(visited_today)]
    if not left:
        return []
    n = min(len(left), rng.randint(2, max(2, max_sites)))
    picked = rng.sample(left, n)
    return [{"url": s["url"], "host": host_of(s["url"]), "read_s": round(rng.uniform(25, 110), 1), "scrolls": rng.randint(2, 6), "follow": rng.choice([0, 0, 1, 2])} for s in picked]


def safe_link(href, text, base_url):
    """May this link be followed? Same site only, a headline-like text, nothing that logs in, buys, downloads, shares, tracks or advertises. Returns the absolute URL or None. Pure."""
    if not href or href.startswith("#"):
        return None
    absu = urljoin(base_url, href)
    pu, pb = urlparse(absu), urlparse(base_url)
    if pu.scheme not in ("http", "https") or host_of(absu) != host_of(base_url):
        return None
    if len((text or "").strip()) < 15 or BAD_LINK.search(absu) or BAD_LINK.search(text or "") or FILE_EXT.search(pu.path):
        return None
    if pu.path.rstrip("/") == pb.path.rstrip("/"):
        return None
    return absu.split("#")[0]


LINKS_JS = """() => { const root = document.querySelector('article, main, [role=main]') || document.body;
  return [...root.querySelectorAll('a[href]')].filter(a => { const r = a.getBoundingClientRect(); return r.width > 20 && r.height > 8 && !a.closest('nav, header, footer, aside, [role=navigation], [aria-label*=ad i], [class*=ad-], [id*=ad-]') &&
    !/(sponsored|nofollow)/i.test(a.rel || ''); }).slice(0, 60).map(a => ({ href: a.getAttribute('href'), text: (a.innerText || '').replace(/\\s+/g, ' ').trim().slice(0, 120) })); }"""


async def run_session(fx, page, plan, goto, url_allowed, rng):
    """Carry out a plan. `goto(fx, page, url, where)` is the project's guarded navigation (allowlist, budget, challenge guard). Returns {"visited": [hosts], "pages": n, "followed": n}."""
    visited, pages, followed = [], 0, 0
    for step in plan:
        if not url_allowed(step["url"]):
            continue
        await goto(fx, page, step["url"], f"browse {step['host']}")
        pages += 1
        visited.append(step["host"])
        for label in CONSENT_BUTTONS[:6]:   # the least-data option, if a consent notice is showing
            try:
                b = page.get_by_role("button", name=label, exact=True)
                if await b.count():
                    await fx.click(page, b.first, check=False)
                    await fx.idle(1.0, 2.0)
                    break
            except Exception:
                pass
        await fx.dwell(chars=int(step["read_s"] * 22))
        await fx.scroll_read(page, step["scrolls"])
        links = []
        if step["follow"]:
            try:
                for a in await page.evaluate(LINKS_JS):
                    u = safe_link(a.get("href"), a.get("text"), page.url)
                    if u and u not in links and url_allowed(u):
                        links.append(u)
            except Exception:
                links = []
        for u in rng.sample(links, min(step["follow"], MAX_FOLLOW_PER_SITE, len(links))):
            await goto(fx, page, u, f"browse {step['host']} (a headline)")
            pages += 1
            followed += 1
            await fx.dwell(chars=int(rng.uniform(15, 60) * 22))
            await fx.scroll_read(page, rng.randint(1, 4))
        await fx.idle(4.0, 16.0)   # a person does not hop straight to the next site
    return {"visited": visited, "pages": pages, "followed": followed}
