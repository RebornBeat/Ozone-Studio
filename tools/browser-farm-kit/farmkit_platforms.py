"""farmkit_platforms: what a draft must satisfy before ANY person or script puts it on a platform. Pure functions, standard library only, no network.

Why it exists: a project that publishes to several platforms (X, Reddit, YouTube, TikTok, Discord, Roblox) needs one place that knows each platform's text limits, how links and
tags are treated, what disclosure looks like, and the safety rules that matter most when part of the audience is children. A draft that fails an ERROR here is not posted; a WARN is
shown to the person who approves it. Nothing here posts, signs in, or decides: it only reads a draft and reports.

EVERY LIMIT BELOW IS A CLAIM TO VERIFY. Each platform row carries `verified: False` and a `check_at` pointer: platforms change their limits and rules, and the rows here came from
public documentation and third-party guides, not from the platforms' own contracts with us. A project overrides any value with `limits={...}` (for example after reading the platform's
current help page) and sets the date it checked.

Audiences: "adults", "general" (default), "mixed" (a game whose players include children). For "mixed" the child-safety checks are errors, not warnings.
"""
import re

# ----------------------------------------------------------------------------------------------- the platform table (all unverified claims)
PLATFORMS = {
    "x": {"label": "X", "text_max": 280, "title_max": 0, "link_counts_as": 23, "hashtags_warn": 2, "mentions_warn": 3, "min_age": 13, "needs_title": False,
          "check_at": "X help centre: post length; X rules: platform manipulation and spam", "verified": False,
          "note": "280 weighted characters on a standard account (longer on paid accounts: set limits={'text_max': N}); every link counts as 23"},
    "reddit": {"label": "Reddit", "text_max": 40000, "title_max": 300, "hashtags_warn": 0, "min_age": 13, "needs_title": True,
               "check_at": "Reddit's content policy and the subreddit's own rules (self-promotion)", "verified": False,
               "note": "title 300, body 40000; each subreddit sets its own rules on self-promotion: read them first, never post the same link across subreddits"},
    "youtube": {"label": "YouTube", "text_max": 5000, "title_max": 100, "hashtags_warn": 15, "min_age": 13, "needs_title": True,
                "check_at": "YouTube Help: title and description limits; made-for-kids (COPPA) requirements", "verified": False,
                "note": "title 100, description 5000 bytes; more than 15 hashtags and YouTube ignores them all; every video must be marked made-for-kids or not"},
    "tiktok": {"label": "TikTok", "text_max": 2200, "title_max": 0, "hashtags_warn": 5, "min_age": 13, "needs_title": False,
               "check_at": "TikTok Help Center: caption length; branded content / content disclosure setting", "verified": False,
               "note": "caption 2200 (a longer limit has been reported: verify); branded content needs the platform's disclosure setting as well as a label in the text"},
    "discord": {"label": "Discord", "text_max": 2000, "title_max": 0, "hashtags_warn": 0, "min_age": 13, "needs_title": False,
                "check_at": "Discord Developer Policy and webhook documentation; Discord Terms (minimum age)", "verified": False,
                "note": "a message is 2000 characters; the minimum age to use Discord is 13: do not invite younger players"},
    "roblox": {"label": "Roblox", "text_max": 255, "title_max": 0, "hashtags_warn": 0, "min_age": 0, "needs_title": False,
               "kinds": {"shout": 255, "description": 1000},
               "check_at": "Roblox Creator Hub documentation and Community Standards (off-platform links, advertising standards)", "verified": False,
               "note": "a community shout is about 255 characters and an experience description about 1000 (from memory: verify); links to other sites are allowed only through the Social Links settings, never in text"},
}

DISCLOSURE_RE = re.compile(r"(?<![\w#])(#ad|#sponsored|#affiliate|#partner|#paidpartnership|sponsored|paid partnership|paid promotion|affiliate link|in partnership with)(?![\w])", re.I)
URL_RE = re.compile(r"(?:https?://|www\.)[^\s<>\"')\]]+", re.I)
EMAIL_RE = re.compile(r"[A-Za-z0-9._%+-]+@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+")
PHONE_RE = re.compile(r"(?<![\w.])\+?\d[\d\s().-]{8,}\d(?![\w])")
SHORTENERS = ("bit.ly", "tinyurl.com", "t.co", "goo.gl", "ow.ly", "is.gd", "buff.ly", "cutt.ly", "rb.gy")
OFF_PLATFORM_HOSTS = ("discord.gg", "discord.com", "discordapp.com", "youtube.com", "youtu.be", "twitter.com", "x.com", "tiktok.com", "twitch.tv", "instagram.com", "facebook.com", "reddit.com", "t.me", "wa.me")

# private contact and personal-data requests: a public post that invites a child into a private channel or asks for personal details
PRIVATE_CONTACT_RE = re.compile(r"\b(dm|pm)\s+(me|us)\b|\b(direct|private)\s+message\s+(me|us)\b|\badd\s+me\s+(on|at)\b|\b(whatsapp|telegram|snapchat|kik)\b", re.I)
PERSONAL_ASK_RE = re.compile(r"how\s+old\s+are\s+you|what(?:'s|\s+is)\s+your\s+(?:real\s+name|age|address|school|phone|number|email)|where\s+do\s+you\s+live|send\s+(?:me\s+)?(?:a\s+)?(?:pic|photo|picture|selfie)", re.I)
FREE_ROBUX_RE = re.compile(r"free\s+robux|robux\s+(?:generator|giveaway|hack)|(?:get|earn|win)\s+robux\s+(?:free|now|fast)|\bgift\s*card\s+(?:giveaway|code)s?\b", re.I)
GAMBLING_RE = re.compile(r"\b(gambl\w*|casino|jackpot|slot\s+machine|loot\s*box(?:es)?|bet(?:ting)?\s+(?:robux|items?|coins?))\b", re.I)
ENGAGEMENT_TRADE_RE = re.compile(r"\bf4f\b|\bfollow\s*(?:for|4)\s*follow\b|\bsub\s*(?:for|4)\s*sub\b|\blike\s*(?:for|4)\s*like\b|\bretweet\s+to\s+win\b|\bfollow\s+(?:and|&)\s+(?:rt|retweet|repost)\s+to\s+win\b", re.I)
SHOUTING_MIN = 25


def _f(level, code, message):
    return {"level": level, "code": code, "message": message}


def platform_info(platform):
    if platform not in PLATFORMS:
        raise ValueError(f"unknown platform {platform!r}: one of {sorted(PLATFORMS)}")
    return PLATFORMS[platform]


def find_links(text):
    return [u.rstrip(".,;:!?") for u in URL_RE.findall(text or "")]


def host_of(url):
    m = re.match(r"(?:https?://)?([^/\s:?#]+)", url or "", re.I)
    h = (m.group(1) if m else "").lower()
    return h[4:] if h.startswith("www.") else h


def has_phone_number(text):
    """True for a run of 10-15 digits written the way a phone number is (spaces, dashes, dots, brackets, a plus). Dates and thousands-separated counts ('1 000 000 000', '2026-12-29') are not phone numbers."""
    for m in PHONE_RE.finditer(text or ""):
        s = m.group(0).strip()
        digits = re.sub(r"\D", "", s)
        if not 10 <= len(digits) <= 15:
            continue
        if re.fullmatch(r"\d{4}-\d{2}-\d{2}.*", s) or re.fullmatch(r"\d{1,3}([ .]\d{3})+", s):
            continue
        return True
    return False


def has_disclosure(text):
    """True when the text carries a clear sponsorship or affiliate label as a WHOLE token ('#ad' matches, '#add' does not)."""
    return bool(DISCLOSURE_RE.search(text or ""))


def x_weighted_length(text, link_len=23):
    """Approximate X's weighted length: a link counts as `link_len`; characters in the Latin/general ranges weigh 1, all others (CJK, most emoji) weigh 2. It errs long (each code point of an
    emoji sequence counts), so a draft that passes here fits."""
    t = text or ""
    for u in sorted(set(find_links(t)), key=len, reverse=True):  # longest first: a link that is the start of another must not cut it
        t = t.replace(u, "\x00" * link_len)
    total = 0
    for ch in t:
        c = ord(ch)
        total += 1 if (c <= 4351 or 8192 <= c <= 8205 or 8208 <= c <= 8223 or 8242 <= c <= 8247 or ch == "\x00") else 2
    return total


def length_for(platform, text):
    """The length that counts toward the platform's limit."""
    if platform == "x":
        return x_weighted_length(text, platform_info("x")["link_counts_as"])
    return len(text or "")


def limit_for(platform, kind="", limits=None):
    info = platform_info(platform)
    if limits and "text_max" in limits:
        return int(limits["text_max"])
    return int((info.get("kinds") or {}).get(kind) or info["text_max"])


def normalized(text):
    return re.sub(r"\s+", " ", (text or "").strip().lower())


def lint(platform, text, *, title="", links=(), sponsored=False, affiliate=False, audience="general", kind="", limits=None, has_media=False):
    """Read one draft and return findings: [{"level": "error"|"warn", "code": ..., "message": ...}]. An ERROR means do not post. Never raises for content (only for an unknown platform)."""
    info = platform_info(platform)
    lim = {**{k: v for k, v in info.items() if isinstance(v, (int, bool))}, **(limits or {})}
    out = []
    text = text or ""
    title = title or ""
    if audience not in ("adults", "general", "mixed"):
        out.append(_f("error", "AUDIENCE", f"audience must be adults, general or mixed, not {audience!r}"))
        audience = "mixed"
    kid_level = "error" if audience == "mixed" else "warn"
    stripped = text.strip()
    if not stripped and not title.strip():
        if has_media and platform in ("tiktok", "youtube"):
            return out  # a video post may carry its words in the video
        out.append(_f("error", "EMPTY", "the draft has no text"))
        return out
    # length
    n, mx = length_for(platform, text), limit_for(platform, kind, limits)
    if n > mx:
        out.append(_f("error", "TOO_LONG", f"{info['label']} text is {n} long, the limit used here is {mx} (an unverified claim: see the platform row)"))
    if info.get("needs_title") and not title.strip():
        out.append(_f("error", "TITLE_REQUIRED", f"{info['label']} needs a title"))
    tmax = int(lim.get("title_max", 0))
    if tmax and len(title) > tmax:
        out.append(_f("error", "TITLE_TOO_LONG", f"title is {len(title)} long, the limit used here is {tmax}"))
    # disclosure
    if (sponsored or affiliate) and not has_disclosure(text) and not has_disclosure(title):
        out.append(_f("error", "DISCLOSURE_MISSING", "a sponsored or affiliate draft must say so in its own text (for example #ad or 'sponsored'); the platform's own disclosure setting is also needed where it has one"))
    if not (sponsored or affiliate) and has_disclosure(text):
        out.append(_f("warn", "DISCLOSURE_UNMARKED", "the text mentions sponsorship but the draft is not marked sponsored or affiliate: set the flag so it is tracked"))
    # links
    all_links = list(dict.fromkeys(list(links) + find_links(text) + find_links(title)))
    for u in all_links:
        h = host_of(u)
        if platform == "roblox" and any(h == x or h.endswith("." + x) for x in OFF_PLATFORM_HOSTS):
            out.append(_f("error", "ROBLOX_OFF_PLATFORM_LINK", f"a link to {h} in Roblox text: Roblox allows links to other sites only through the Social Links settings of the experience or community (a claim to verify)"))
        elif platform == "roblox":
            out.append(_f("warn", "ROBLOX_LINK", f"a link in Roblox text ({h}): confirm Roblox allows it"))
        if any(h == s or h.endswith("." + s) for s in SHORTENERS):
            out.append(_f("warn", "LINK_SHORTENER", f"{h} is a link shortener: platforms and readers distrust them; use the real address"))
        if u.lower().startswith("http://"):
            out.append(_f("warn", "LINK_NOT_HTTPS", f"{u[:60]} is not https"))
    if platform == "x" and len(all_links) > 2:
        out.append(_f("warn", "MANY_LINKS", "more than two links in one X post"))
    if platform == "roblox" and re.search(r"\bdiscord\b", text, re.I) and not any(e["code"] == "ROBLOX_OFF_PLATFORM_LINK" for e in out):
        out.append(_f("warn", "ROBLOX_DISCORD_WORD", "the word 'discord' in Roblox text has been reported to be filtered or moderated: use the Social Links field instead"))
    # tags and mentions (read from the words, not from inside an address: a link's @name or #section is not a mention or a tag)
    plain = URL_RE.sub(" ", text)
    tags = re.findall(r"(?<![\w&])#\w+", plain)
    tw = int(lim.get("hashtags_warn", 0))
    if platform == "reddit" and tags:
        out.append(_f("warn", "HASHTAGS_UNUSED", "hashtags are not used on Reddit"))
    elif tw and len(tags) > tw:
        out.append(_f("warn", "MANY_HASHTAGS", f"{len(tags)} hashtags ({info['label']} reads more than {tw} as noise" + (" and YouTube ignores all of them above 15" if platform == "youtube" else "") + ")"))
    mentions = re.findall(r"(?<![\w@])@\w{1,30}", plain)
    mw = int(lim.get("mentions_warn", 0))
    if mw and len(mentions) > mw:
        out.append(_f("warn", "MANY_MENTIONS", f"{len(mentions)} @mentions: unsolicited mass mentions are spam"))
    if platform == "discord" and re.search(r"@(everyone|here)\b", text):
        out.append(_f("error", "DISCORD_MASS_PING", "@everyone / @here: a webhook post must not ping the whole server (the sender also blocks it)"))
    # privacy: never post contact details
    if EMAIL_RE.search(text):
        out.append(_f("error", "EMAIL_IN_TEXT", "an email address in a public post"))
    if has_phone_number(plain):   # a game's address has a long numeric id: that is not a phone number
        out.append(_f("error", "PHONE_IN_TEXT", "something that looks like a phone number in a public post"))
    # child safety (errors for a mixed audience)
    if PRIVATE_CONTACT_RE.search(text):
        out.append(_f(kid_level, "PRIVATE_CONTACT", "invites people into private messages or another chat app: do not invite children into private contact; keep conversation public and moderated"))
    if PERSONAL_ASK_RE.search(text):
        out.append(_f(kid_level, "PERSONAL_DATA_ASK", "asks for age, name, address, school, contact details or a photo: never collect personal data from children"))
    if GAMBLING_RE.search(text):
        out.append(_f(kid_level, "GAMBLING_LANGUAGE", "gambling-like wording: mechanics or promotion like this aimed at children needs legal review"))
    # scams and manipulation
    if FREE_ROBUX_RE.search(text):
        out.append(_f("error", "FREE_ROBUX", "free-Robux promises are the scam pattern platforms remove accounts for: never promise Robux, generators or gift-card giveaways"))
    if ENGAGEMENT_TRADE_RE.search(text):
        out.append(_f("error", "ENGAGEMENT_TRADE", "follow-for-follow, like-for-like, sub-for-sub or 'repost to win': engagement trading is platform manipulation"))
    letters = [c for c in plain if c.isalpha()]
    if len(letters) >= SHOUTING_MIN and sum(c.isupper() for c in letters) / len(letters) > 0.6:
        out.append(_f("warn", "SHOUTING", "mostly capital letters"))
    # platform-specific reminders that no text check can settle
    if platform == "youtube" and audience in ("mixed",):
        out.append(_f("warn", "YOUTUBE_MADE_FOR_KIDS", "set each video's made-for-kids answer honestly in YouTube Studio: it decides whether comments and personalised ads are allowed"))
    if platform in ("tiktok", "youtube", "x") and (sponsored or affiliate):
        out.append(_f("warn", "PLATFORM_DISCLOSURE_SETTING", f"{info['label']} also has its own paid-partnership / branded-content setting: turn it on when posting"))
    if audience == "mixed" and int(info.get("min_age", 0)) >= 13:
        out.append(_f("warn", "MIN_AGE", f"{info['label']} requires users to be {info['min_age']}+: this channel is for teenagers and adults; players under 13 are reached inside Roblox and through parents"))
    return out


# What an operator may knowingly accept for ONE draft (recorded with the approval). Everything else that is an ERROR can never be overridden: contact with children, personal-data requests,
# addresses and numbers, free-Robux promises, engagement trading, mass pings, a missing disclosure.
OVERRIDABLE = {"TOO_LONG", "GAMBLING_LANGUAGE", "ROBLOX_OFF_PLATFORM_LINK", "TITLE_TOO_LONG"}


def blocking(findings, acked=()):
    """The ERROR findings that still stop a draft once the operator's acknowledgements are applied. An acknowledgement only counts for a code in OVERRIDABLE."""
    ok = {c for c in (acked or ()) if c in OVERRIDABLE}
    return [f for f in findings if f["level"] == "error" and f["code"] not in ok]


def errors(findings):
    return [f for f in findings if f["level"] == "error"]


def warnings(findings):
    return [f for f in findings if f["level"] == "warn"]


def render_findings(findings):
    if not findings:
        return "no findings"
    return "\n".join(f"  {f['level'].upper():5} {f['code']}: {f['message']}" for f in findings)


def duplicate_of(text, recent_texts):
    """The first earlier text that is the same after whitespace and case are ignored, or None. Posting identical text twice is spam on every platform."""
    n = normalized(text)
    for t in recent_texts:
        if n and normalized(t) == n:
            return t
    return None


HOW_TO_POST = {
    "reddit": "Open the subreddit, read its rules and sidebar first, then Create Post. Title and body as below. Read the self-promotion rule: if a link is not allowed, post without it.",
    "youtube": "YouTube Studio > Create. For a community post use Posts; for a video paste the title and description. Set 'made for kids' honestly; turn on paid promotion if sponsored.",
    "tiktok": "Upload the video, paste the caption, set the content disclosure toggle if sponsored. Use only original or licensed audio.",
    "roblox": "Creator Hub or the community page: paste into the field named below. Do not put links in the text; use the Social Links settings.",
    "discord": "Paste into the announcements channel of your own server (or let the webhook sender do it for an approved draft).",
    "x": "The farm posts approved X drafts; to post by hand, paste the text and attach the media listed.",
}


def hand_post_block(platform, draft):
    """A copy-ready block for posting a draft by hand: where, title, text, link, then the command that records it."""
    info = platform_info(platform)
    lines = [f"== {info['label']}  draft {draft.get('id', '?')}  ==", HOW_TO_POST.get(platform, "")]
    if draft.get("community"):
        lines.append(f"Where: {draft['community']}")
    if draft.get("title"):
        lines += ["", "TITLE:", draft["title"]]
    lines += ["", "TEXT:", draft.get("text", "")]
    if draft.get("link"):
        lines += ["", f"LINK: {draft['link']}"]
    if draft.get("media"):
        lines += ["", "MEDIA: " + ", ".join(draft["media"])]
    lines += ["", f"After posting, record it:  fxi.py draft posted {draft.get('id', '<id>')} --url <the address of the post>"]
    return "\n".join(l for l in lines if l is not None)


# ----------------------------------------------------------------------------------------------- the publish gate (pure): is this draft allowed out NOW, and what do the page's fields get?
import datetime as _dt
import hashlib as _hl
import os as _os

APPROVER = "operator"
MEDIA_ONLY_OK = {"tiktok", "youtube"}   # a video post may carry its words in the video: the caption can be empty there


def text_hash(text):
    """The same fingerprint the project's X path uses (whitespace and case ignored), so a text is the same text wherever it was posted."""
    return _hl.sha256(re.sub(r"\s+", " ", (text or "").strip().lower()).encode()).hexdigest()[:16]


def _utcnow():
    return _dt.datetime.now(_dt.timezone.utc).replace(tzinfo=None)   # naive UTC, the same convention as the rest of the project


def _parse_iso(s):
    try:
        return _dt.datetime.fromisoformat(str(s).rstrip("Z"))
    except Exception:
        return None


def draft_problems(draft, *, profile=None, now=None, recent_texts=(), recent_hashes=(), limits=None, media_exists=None, audience="general"):
    """Everything that stops this draft being published right now; [] means it may go. Pure: the caller supplies the clock, the recent texts and the media check.
    The approval fields are the operator's: this never sets them and a script cannot make a draft pass by editing anything but them."""
    out = []
    platform = draft.get("platform", "x")
    try:
        platform_info(platform)
    except ValueError as e:
        return [str(e)]
    kind = draft.get("kind", "post")
    if kind not in ("post", "reply"):
        out.append(f"kind must be post or reply, not {kind!r}")
    if profile and draft.get("profile") and draft["profile"] != profile:
        out.append(f"the draft is assigned to profile {draft['profile']}, not {profile}")
    if not draft.get("approved") or draft.get("approved_by") != APPROVER or not draft.get("approved_at"):
        out.append("the draft is not approved by the operator (fxi.py draft approve)")
    if draft.get("posted_at"):
        out.append("the draft was already posted")
    if draft.get("attempted_at"):
        out.append(f"a previous attempt ({draft['attempted_at']}) may have been cut off after the Post click: check the account by hand, then approve the draft again to allow another try")
    nb = _parse_iso(draft.get("not_before")) if draft.get("not_before") else None
    if nb and (now or _utcnow()) < nb:
        out.append(f"scheduled for {draft['not_before']}: not yet")
    text = (draft.get("text") or "").strip()
    media = list(draft.get("media") or [])
    if not text and not (media and platform in MEDIA_ONLY_OK):
        out.append("the draft has no text")
    if kind == "reply" and not draft.get("reply_to"):
        out.append("a reply needs reply_to (the address of the post being answered)")
    exists = media_exists or _os.path.isfile
    for m in media:
        if not exists(m):
            out.append(f"media file not found: {m}")
    findings = lint(platform, draft.get("text") or "", title=draft.get("title") or "", links=[draft["link"]] if draft.get("link") else [],
                    sponsored=bool(draft.get("sponsored")), affiliate=bool(draft.get("affiliate")), audience=draft.get("audience") or audience,
                    kind=draft.get("text_kind") or "", limits=limits, has_media=bool(media))
    for f in blocking(findings, draft.get("acked") or ()):
        out.append(f"{f['code']}: {f['message']}")
    if text and (duplicate_of(text, recent_texts) is not None or text_hash(text) in set(recent_hashes)):
        out.append("the same text was already posted recently (identical text twice is spam)")
    return out


TITLE_WORDS = ("title", "headline", "subject")
LINK_WORDS = ("url", "link", "website", "href")
COMMUNITY_WORDS = ("community", "subreddit", "flair")
TEXT_WORDS = ("text", "body", "caption", "description", "content", "message", "post", "comment", "reply", "shout", "announcement", "tweet", "status", "update", "details")


def _tokens(name):
    return [t for t in re.split(r"[^a-z0-9]+", (name or "").lower()) if t]


def flow_params(flow):
    """The parameter names a taught flow types in (in step order, without repeats)."""
    seen, out = set(), []
    for s in flow.get("steps", []):
        src = s.get("source") or {}
        if s.get("type") == "type" and "param" in src and src["param"] not in seen:
            seen.add(src["param"])
            out.append(src["param"])
    return out


def draft_field_for(param, explicit=None):
    """Which draft field a taught flow's parameter takes: the flow's own `draft_map` first, then the parameter's words. None when it cannot be told (the operator maps it)."""
    if explicit and param in explicit:
        return explicit[param]
    toks = _tokens(param)
    for words, field in ((TITLE_WORDS, "title"), (LINK_WORDS, "link"), (COMMUNITY_WORDS, "community"), (TEXT_WORDS, "text")):
        if any(t in words for t in toks):
            return field
    return None


def map_draft_params(flow, draft):
    """{param: value} for every typed parameter of the flow, taken from the approved draft. Raises ValueError naming EVERY parameter that has no field or no value, so nothing runs with a gap."""
    explicit = flow.get("draft_map") or {}
    params, problems = {}, []
    for p in flow_params(flow):
        field = draft_field_for(p, explicit)
        if field is None:
            problems.append(f"parameter '{p}' has no draft field (set it: fxi.py flow map FLOW {p} title|text|link|community)")
            continue
        v = draft.get(field)
        if v is None or str(v).strip() == "":
            problems.append(f"parameter '{p}' needs the draft's {field}, which is empty")
        else:
            params[p] = str(v)
    if problems:
        raise ValueError("cannot publish, nothing was touched: " + "; ".join(problems))
    return params


POST_URL_HINTS = {"x": r"/status/\d+", "reddit": r"/comments/[a-z0-9]+", "youtube": r"(/post/|/community|watch\?v=|/shorts/)", "tiktok": r"/video/\d+", "discord": r"/channels/\d+", "roblox": r"roblox\.com/(communities|groups|games)"}


def looks_like_post_url(platform, url):
    """Whether the address a flow ended on is plausibly the new post. Only plausible, never proof: the record says 'unconfirmed' otherwise."""
    pat = POST_URL_HINTS.get(platform)
    return bool(pat and url and re.search(pat, url, re.I))


def post_record(draft, how, *, url="", ref="", now=None, confirmed=None):
    """The row that goes in the project's record of what was published (how: farm_x | farm_flow | webhook | by_hand)."""
    if how not in ("farm_x", "farm_flow", "webhook", "by_hand"):
        raise ValueError(f"how must be farm_x, farm_flow, webhook or by_hand, not {how!r}")
    platform = draft.get("platform", "x")
    return {"posted_at": (now or _utcnow()).replace(microsecond=0).isoformat() + "Z", "platform": platform, "draft_id": draft.get("id", ""), "how": how,
            "profile": draft.get("profile", ""), "community": draft.get("community", ""), "url": url or "", "ref": ref or "",
            "confirmed": int(bool(looks_like_post_url(platform, url) if confirmed is None else confirmed)), "title": draft.get("title", ""),
            "text": draft.get("text", ""), "text_hash": text_hash(draft.get("text", "")), "content_id": draft.get("content_id", ""), "campaign_id": draft.get("campaign_id", ""),
            "sponsored": int(bool(draft.get("sponsored") or draft.get("affiliate")))}
