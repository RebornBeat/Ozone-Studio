"""farmkit_metrics: read the PUBLIC counters on a community's own pages (a game's visits and favourites, a community's members, a channel's subscribers, a server's member count) from page text.
Pure functions over text that a browser script already read; standard library only; no network, no browser.

Why text and not selectors: these sites change their markup often and their wording rarely. Each reader looks for a LABEL ('Favorites', 'subscribers', 'Members') next to a NUMBER, in either
order ('12K Followers' or 'Followers 12K' or 'Followers\\n12K'), and returns None for anything it cannot find. None is the honest answer: a missing counter is recorded as missing, never as zero.
The label words below are claims about each site's current wording: UNVERIFIED until a real page has been read. `fxi.py` prints which counters were found so a wrong label is seen at once.

Every function takes the text of ONE page of YOUR OWN property (or a public page you are studying) at human pace; nothing here logs in, clicks or posts.
"""
import re

_NUM = r"(\d[\d.,\u00a0\u202f ]*\d|\d)\s*([kKmMbB])?\+?"   # 1,234  1.2K  12M  5  (a thin or normal space may group thousands)
_MULT = {"": 1, "k": 1e3, "m": 1e6, "b": 1e9}


def parse_number(s):
    """'1,234' -> 1234, '1.2K' -> 1200, '3.4M' -> 3400000, '12K+' -> 12000, '1.234' (a European thousands dot) -> 1234, '' / words -> None."""
    if s is None:
        return None
    t = str(s).strip().replace("\u00a0", " ").replace("\u202f", " ")
    m = re.fullmatch(r"(\d[\d.,  ]*)\s*([kKmMbB]?)\+?", t)
    if not m:
        return None
    digits, suf = m.group(1).replace(" ", ""), m.group(2).lower()
    if suf:   # 1.2K, 3,4M: one separator is a decimal point
        digits = digits.replace(",", ".")
        if digits.count(".") > 1:
            return None
        try:
            return int(round(float(digits) * _MULT[suf]))
        except ValueError:
            return None
    if re.fullmatch(r"\d{1,3}([.,]\d{3})+", digits):   # thousands separators: 1,234,567 or 1.234.567
        return int(re.sub(r"[.,]", "", digits))
    if re.fullmatch(r"\d+", digits):
        return int(digits)
    return None


def _find(text, labels, order="after", window=40):
    """(value, evidence): the number written next to any of `labels` (case-insensitive, whole word) and the short piece of page text it came from, or (None, '').
    order 'after': the number follows the label ('Visits: 3.4M', 'Visits\\n3.4M'); 'before': it precedes it ('3.4M Visits'); 'either': after, then before (only where a site's layout is not known)."""
    t = text or ""
    for lab in labels:
        pat = re.escape(lab)
        if order in ("after", "either"):
            m = re.search(rf"(?<![A-Za-z]){pat}(?![A-Za-z])[\s:|\-\u2013\u2014]{{0,{window}}}?{_NUM}(?![\w%])", t, re.I)
            if m:
                v = parse_number(m.group(1) + (m.group(2) or ""))
                if v is not None:
                    return v, re.sub(r"\s+", " ", m.group(0))[:80]
        if order in ("before", "either"):
            m = re.search(rf"(?<![\w.,]){_NUM}\s{{0,{window}}}?(?<![A-Za-z]){pat}(?![A-Za-z])", t, re.I)
            if m:
                v = parse_number(m.group(1) + (m.group(2) or ""))
                if v is not None:
                    return v, re.sub(r"\s+", " ", m.group(0))[:80]
    return None, ""


# Each reader returns {metric: (value, evidence)}. The label words and the order are claims about each site's current layout: UNVERIFIED until a real page has been read.
def parse_roblox_game(text):
    out = {"active": _find(text, ["Active", "Playing"], "after"), "favorites": _find(text, ["Favorites", "Favourites"], "after"), "visits": _find(text, ["Visits"], "after")}
    pcts = re.findall(r"(?<![\d.])(\d{1,3})%", text or "")
    out["like_pct"] = (int(pcts[0]), f"{pcts[0]}%") if len(pcts) == 1 and int(pcts[0]) <= 100 else (None, "")   # only when the page shows exactly one percentage
    return out


def parse_roblox_community(text):
    return {"members": _find(text, ["Members"], "either")}


def parse_youtube_channel(text):
    return {"subscribers": _find(text, ["subscribers", "subscriber"], "before"), "videos": _find(text, ["videos", "video"], "before")}


def parse_tiktok_profile(text):
    return {"followers": _find(text, ["Followers"], "before"), "following": _find(text, ["Following"], "before"), "likes": _find(text, ["Likes"], "before")}


def parse_reddit_sub(text):
    return {"members": _find(text, ["members", "subscribers"], "before"), "weekly_visitors": _find(text, ["weekly visitors"], "before"),
            "weekly_contributors": _find(text, ["weekly contributions", "weekly contributors"], "before"), "online": _find(text, ["online"], "before")}


def parse_discord_invite(data):
    """From the public invite JSON (`approximate_member_count`, `approximate_presence_count`). Anything else is None."""
    if not isinstance(data, dict):
        return {"members": (None, ""), "online": (None, "")}

    def n(k):
        v = data.get(k)
        return (int(v), f"{k}={int(v)}") if isinstance(v, (int, float)) and not isinstance(v, bool) and v >= 0 else (None, "")
    return {"members": n("approximate_member_count"), "online": n("approximate_presence_count")}


def parse_x_profile(text):
    return {"followers": _find(text, ["Followers"], "before"), "following": _find(text, ["Following"], "before"), "posts": _find(text, ["posts", "tweets"], "before")}


PARSERS = {"roblox_game": parse_roblox_game, "roblox_community": parse_roblox_community, "youtube_channel": parse_youtube_channel, "tiktok_profile": parse_tiktok_profile,
           "reddit_sub": parse_reddit_sub, "x_profile": parse_x_profile}

KINDS = {"roblox_game": ("roblox", "game"), "roblox_community": ("roblox", "community"), "youtube_channel": ("youtube", "channel"), "tiktok_profile": ("tiktok", "profile"),
         "reddit_sub": ("reddit", "subreddit"), "discord_invite": ("discord", "server"), "x_profile": ("x", "profile")}


def read_counters_ex(kind, text_or_json):
    """{metric: (value, evidence)} for a page of this kind (a key in KINDS); every metric the reader knows is present, with value None when not found."""
    if kind == "discord_invite":
        return parse_discord_invite(text_or_json)
    if kind not in PARSERS:
        raise ValueError(f"unknown kind {kind!r}: one of {sorted(KINDS)}")
    return PARSERS[kind](text_or_json if isinstance(text_or_json, str) else "")


def read_counters(kind, text_or_json):
    """{metric: value or None}."""
    return {k: v for k, (v, _) in read_counters_ex(kind, text_or_json).items()}


def metric_rows(kind, label, counters_ex, note=""):
    """Rows for community_metrics.csv from read_counters_ex(): one per metric. A counter that was not found yields a row with an empty value and a note, so the gap is visible, not silent;
    a found one carries the page text it came from (`evidence`) so a wrong label or order is seen the first time, not after a month of wrong numbers."""
    if kind not in KINDS:
        raise ValueError(f"unknown kind {kind!r}")
    platform, what = KINDS[kind]
    rows = []
    for metric, (value, evidence) in counters_ex.items():
        rows.append({"platform": platform, "kind": what, "property": label, "metric": metric, "value": "" if value is None else value, "evidence": evidence,
                     "note": (note + " " if note else "") + ("" if value is not None else "not found on the page (wording may have changed)")})
    return rows
