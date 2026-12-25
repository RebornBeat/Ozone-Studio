"""fxchallenge: IDENTIFY every kind of challenge, restriction and wall a page can show, and say what a human does and what the script does meanwhile. It never answers, solves or bypasses anything.

How it works: the page is read natively (SNAP_JS: dialogs, headings, visible inputs, visible frames, markers, title; plus the HTTP status the loader saw). classify() is PURE: give it that snapshot and it returns the finding
with its EVIDENCE (the signals that matched, no invented confidence number), the policy (hold for a human / wait for an automatic check / cool down / stop the account / note only), and the steps for the human.
Text is only matched where a challenge would actually be: inside dialogs, in headings, and in the whole page only when the page is short (an interstitial). A timeline post that says "press and hold" is content, not a challenge.
Written 2026-12-24, UNRUN. The patterns are claims about each site's wording and markup: every unknown page is saved as a sample (fx.identify) so the catalog is extended from real evidence.
"""
import re

# ------------------------------------------------------------------------------------------------------- the catalog
# policy.action: hold (alert + wait for a human) | auto_wait (a browser check that resolves itself: wait, then hold if it does not) | cooldown (stop this session, do not touch the platform for N minutes)
#                | stop (block the profile until the operator lifts it) | retry (reload once, then cooldown) | note (record, continue)
CATALOG = {
    "captcha_checkbox": dict(label="CAPTCHA, checkbox ('I'm not a robot' / 'verify you are human')", policy=dict(action="hold", wait_s=1800),
                             human=["Open the profile's live view.", "Tick the box / do the one action the widget asks for.", "If it then shows pictures, that is the image kind: finish it too.", "Wait for the widget to show done; the script continues by itself, or press resume."],
                             clears_when="the widget is no longer on the page"),
    "captcha_image": dict(label="CAPTCHA, picture selection (select all images / squares / same shape)", policy=dict(action="hold", wait_s=1800),
                          human=["Open the live view.", "Pick the pictures the prompt asks for, then press Verify.", "A new round may appear: finish every round.", "Resume when the widget has gone."], clears_when="the widget is no longer on the page"),
    "captcha_slider": dict(label="CAPTCHA, slider or puzzle (drag the slider / drag the piece into place)", policy=dict(action="hold", wait_s=1800),
                           human=["Open the live view.", "Drag the slider or piece yourself with the mouse (the script does not touch it).", "Resume when the puzzle has gone."], clears_when="the puzzle is no longer on the page"),
    "captcha_press_hold": dict(label="CAPTCHA, press and hold a button", policy=dict(action="hold", wait_s=1800),
                               human=["Open the live view.", "Press and hold the button until it completes.", "Resume when the prompt has gone."], clears_when="the prompt is no longer on the page"),
    "captcha_turnstile": dict(label="Cloudflare Turnstile ('verify you are human' box)", policy=dict(action="hold", wait_s=1800),
                              human=["Open the live view.", "Tick the Cloudflare box if it asks; it often completes by itself once you move the pointer a little.", "Resume when the page loads."], clears_when="the widget is no longer on the page"),
    "arkose_puzzle": dict(label="Arkose / FunCaptcha puzzle (X 'Authenticate', rotate or match pictures)", policy=dict(action="hold", wait_s=1800, after_clear_cooldown_h=0),
                          human=["Open the live view.", "Press Authenticate / Start, then solve the puzzle by hand (rotate, pick, match).", "Several rounds are normal: finish all.", "Resume when the page moves on."], clears_when="the puzzle is no longer on the page"),
    "interstitial_cloudflare": dict(label="Cloudflare 'Just a moment' / browser check", policy=dict(action="auto_wait", wait_s=30, then="hold"),
                                    human=["Usually nothing: the check finishes by itself in a real browser within about 30 seconds.", "If it stays, open the live view and complete any box it shows."], clears_when="the page loads"),
    "verify_code": dict(label="Verification code (sent to email or phone)", policy=dict(action="hold", wait_s=1800),
                        human=["Check the email or phone the account uses.", "Type the code into the live view.", "Resume when the page moves on."], clears_when="the code field is gone"),
    "verify_2fa": dict(label="Two-factor authentication (authenticator app or backup code)", policy=dict(action="hold", wait_s=1800),
                       human=["Open your authenticator app.", "Type the current code (or a backup code) in the live view.", "Resume when the page moves on."], clears_when="the code field is gone"),
    "verify_phone": dict(label="Phone number requested or must be verified", policy=dict(action="hold", wait_s=3600),
                         human=["Decide whether to give a number for this account (the scripts never rent, buy or generate numbers).", "If yes, enter it yourself and the code it receives.", "If no, abort: the profile stays unused."], clears_when="the phone prompt is gone"),
    "reauth_password": dict(label="Password requested again (sensitive action or session check)", policy=dict(action="hold", wait_s=1800),
                            human=["Type the password yourself in the live view (it is never in a script or a file).", "Resume when the page moves on."], clears_when="the password prompt is gone"),
    "account_login_required": dict(label="Signed out: the page wants a login", policy=dict(action="hold", wait_s=3600),
                                   human=["Log in yourself in the live view (once; the persistent profile keeps the session).", "Resume when the home page shows."], clears_when="the login form is gone and a logged-in page shows"),
    "login_wall_overlay": dict(label="Login prompt laid over content (signed-out view)", policy=dict(action="hold", wait_s=3600),
                               human=["The session is no longer logged in. Log in by hand in the live view.", "Resume when the overlay is gone."], clears_when="the overlay is gone"),
    "account_unusual_activity": dict(label="Account safety check ('unusual activity', 'confirm it's you')", policy=dict(action="hold", wait_s=3600, after_clear_cooldown_h=24),
                                     human=["Follow the platform's own steps in the live view (email or phone confirmation, password change).", "Resume when it returns to normal.", "The profile then pauses for 24 hours on purpose."], clears_when="the safety prompt is gone"),
    "age_gate": dict(label="Age confirmation required", policy=dict(action="hold", wait_s=1800),
                     human=["Decide whether to confirm the account's age; the scripts never upload an ID or a face.", "Abort to skip it."], clears_when="the prompt is gone"),
    "account_locked": dict(label="Account locked", policy=dict(action="stop", block_hours=None),
                           human=["Read the platform's notice in the live view.", "Follow its own unlock steps yourself, if you choose to.", "Then run: fxi.py account unblock <profile>. Until then no script touches this profile."], clears_when="you lift the block"),
    "account_suspended": dict(label="Account suspended", policy=dict(action="stop", block_hours=None),
                              human=["Read the notice.", "Appeal through the platform if you choose to.", "Do not create a replacement from the same profile or proxy: that is evasion.", "Lift with: fxi.py account unblock <profile>."], clears_when="you lift the block"),
    "account_restricted": dict(label="Account restricted or features limited", policy=dict(action="stop", block_hours=72),
                               human=["Read the notice.", "The profile rests for 72 hours automatically; look at what was posted or followed and lower the caps.", "Lift early with: fxi.py account unblock <profile>."], clears_when="72 hours pass or you lift the block"),
    "rate_limited": dict(label="Rate limited (HTTP 429 / 'rate limit exceeded')", policy=dict(action="cooldown", cooldown_min=45),
                         human=["Nothing to do. The session ends and the profile rests 45 minutes (doubling on repeats).", "If it recurs daily, lower the caps."], clears_when="the cooldown passes"),
    "network_blocked": dict(label="Network or IP blocked (HTTP 403 / 'blocked by network security' / access denied)", policy=dict(action="cooldown", cooldown_min=360),
                            human=["The proxy or IP is flagged. The profile rests 6 hours.", "Do not rotate IPs to get around it on a logged-in profile.", "Check the proxy with a plain page; replace the proxy through the farm client if it stays blocked."], clears_when="the cooldown passes"),
    "bot_check_signin": dict(label="'Sign in to confirm you're not a bot' (YouTube)", policy=dict(action="cooldown", cooldown_min=360),
                             human=["The logged-out IP was flagged. The profile rests 6 hours.", "Signing in with a real account is your choice; the scripts do not."], clears_when="the cooldown passes"),
    "unusual_traffic": dict(label="Google 'unusual traffic from your network'", policy=dict(action="cooldown", cooldown_min=120),
                            human=["The network was flagged. The profile rests 2 hours.", "If a box is shown you may complete it in the live view, but waiting is the better answer."], clears_when="the cooldown passes"),
    "error_generic": dict(label="'Something went wrong' / transient error page", policy=dict(action="retry", wait_s=45, cooldown_min=15),
                          human=["Nothing to do. The page is reloaded once after a pause; a second error ends the session for 15 minutes."], clears_when="the page loads"),
    "unknown_challenge": dict(label="A verification or block this catalog does not know", policy=dict(action="hold", wait_s=1800),
                              human=["Open the live view and read what the page asks.", "Complete it by hand if it is a normal check, or abort.", "The page was saved as a sample: the assistant will add it to the catalog from the evidence."], clears_when="the page returns to normal"),
    # notes: recorded, never stop anything
    "consent_wall": dict(label="Cookie / consent prompt", policy=dict(action="note"), human=["The scripts that visit this site click the least-data option; otherwise ignore."], clears_when="dismissed"),
    "sensitive_content_gate": dict(label="Sensitive-content interstitial", policy=dict(action="note"), human=["Nothing; skipped."], clears_when="n/a"),
    "age_restricted_content": dict(label="Age-restricted item (needs a login to view)", policy=dict(action="note"), human=["Nothing; the item is skipped."], clears_when="n/a"),
    "invisible_captcha_badge": dict(label="Invisible CAPTCHA badge (no challenge shown)", policy=dict(action="note"), human=["Nothing; it scores in the background."], clears_when="n/a"),
    "viewed_profile_unavailable": dict(label="A profile we are only looking at is suspended or missing", policy=dict(action="note"), human=["Nothing; it is not our account."], clears_when="n/a"),
}

SEVERITY = ["account_suspended", "account_locked", "account_restricted", "rate_limited", "network_blocked", "bot_check_signin", "unusual_traffic",
            "arkose_puzzle", "captcha_turnstile", "captcha_image", "captcha_slider", "captcha_press_hold", "captcha_checkbox", "interstitial_cloudflare",
            "account_unusual_activity", "verify_2fa", "verify_code", "verify_phone", "reauth_password", "age_gate", "account_login_required", "login_wall_overlay",
            "error_generic", "unknown_challenge", "consent_wall", "sensitive_content_gate", "age_restricted_content", "invisible_captcha_badge", "viewed_profile_unavailable"]

# ------------------------------------------------------------------------------------------------------- reading the page
SNAP_JS = """() => {
  const vis = (el) => { const r = el.getBoundingClientRect(); if (r.width < 2 || r.height < 2) return false; const s = getComputedStyle(el); return s.visibility !== 'hidden' && s.display !== 'none' && s.opacity !== '0'; };
  const t = (el, n) => ((el.innerText || el.textContent || '').replace(/\\s+/g, ' ').trim()).slice(0, n);
  const vw = innerWidth, vh = innerHeight;
  const dialogs = [...document.querySelectorAll('[role=dialog],[role=alertdialog],[aria-modal=true],dialog[open]')].filter(vis).slice(0, 4).map(d => {
    const r = d.getBoundingClientRect(); return { text: t(d, 700), area: Math.round(100 * Math.min(1, (r.width * r.height) / (vw * vh))) / 100,
      buttons: [...d.querySelectorAll('button,a,[role=button]')].filter(vis).slice(0, 8).map(b => t(b, 40)) }; });
  const headings = [...document.querySelectorAll('h1,h2,[role=heading]')].filter(vis).slice(0, 8).map(h => t(h, 120));
  const body = document.body ? (document.body.innerText || '') : '';
  const short = body.length < 2500;
  const scope = short ? document : (dialogs.length ? null : null);
  const inputs = [...document.querySelectorAll('input,textarea')].filter(vis).filter(i => short || i.closest('[role=dialog],[aria-modal=true],dialog')).slice(0, 8)
    .map(i => ({ type: i.type || '', name: (i.name || '').slice(0, 40), ac: (i.autocomplete || '').slice(0, 30), ph: (i.placeholder || '').slice(0, 40) }));
  const frames = [...document.querySelectorAll('iframe')].slice(0, 12).map(f => { const r = f.getBoundingClientRect(); return { src: (f.src || '').slice(0, 220), w: Math.round(r.width), h: Math.round(r.height), visible: vis(f) }; });
  const markers = [];
  for (const s of document.querySelectorAll('script[src]')) { const u = s.src || ''; if (/captcha|turnstile|arkose|funcaptcha|geetest|datadome|perimeterx|px-cdn/i.test(u)) markers.push('script:' + u.slice(0, 140)); }
  for (const e of document.querySelectorAll('[data-sitekey],[class*=captcha i],[id*=captcha i],[class*=geetest i],[id*=px-captcha],[class*=cf-turnstile i],[id*=cf-challenge i]')) markers.push('el:' + e.tagName.toLowerCase() + '#' + (e.id || '') + '.' + String(e.className || '').slice(0, 50) + (vis(e) ? ' visible' : ' hidden'));
  return { url: location.href, title: document.title.slice(0, 120), body_len: body.length, body_head: body.slice(0, 1500), dialogs, headings, inputs, frames, markers: markers.slice(0, 30),
    has_timeline: !!document.querySelector('[data-testid=primaryColumn],article,[data-testid=tweet]'),
    login_button: !!document.querySelector('[data-testid=loginButton],[data-testid=login],a[href="/login"],a[href*="/i/flow/login"]') || [...document.querySelectorAll('a,button,[role=button]')].some(b => vis(b) && /^(log ?in|sign ?in)$/i.test(t(b, 20))),
    logged_in_nav: !!document.querySelector('[data-testid=SideNav_AccountSwitcher_Button],[data-testid=AppTabBar_Profile_Link]') };
}"""


def norm(s):
    s = (s or "").lower().replace("\u2019", "'").replace("\u2018", "'").replace("\u201c", '"').replace("\u201d", '"').replace("&", " and ")
    return re.sub(r"\s+", " ", s).strip()


def _any(text, phrases):
    return [p for p in phrases if p in text]


# ------------------------------------------------------------------------------------------------------- classification (pure)
P_SUSPENDED = ["account has been suspended", "account is suspended", "account suspended", "your account was suspended"]
P_LOCKED = ["account has been locked", "account is locked", "your account is locked", "we've temporarily locked", "temporarily locked your account"]
P_RESTRICTED = ["temporarily restricted", "your account is restricted", "limited some of your account features", "account has been limited"]
P_RATE = ["rate limit exceeded", "you are being rate limited", "you are rate limited", "too many requests", "exceeded the rate limit"]
P_NETBLOCK = ["blocked by network security", "your request has been blocked", "access denied", "error 1020", "error 1015", "you have been blocked", "whoa there, pardner", "sorry, you have been blocked", "this request was blocked"]
P_BOTSIGN = ["sign in to confirm you're not a bot", "sign in to confirm that you're not a bot"]
P_TRAFFIC = ["unusual traffic from your computer network", "our systems have detected unusual traffic", "unusual traffic from your network"]
P_HOLD = ["press and hold", "press & hold", "press and hold the button", "hold the button until"]
P_SLIDER = ["drag the slider", "drag the puzzle piece", "drag the piece", "slide to verify", "slide to complete the puzzle", "drag the puzzle"]
P_IMAGES = ["select all images", "select all squares", "click verify once there are none left", "select 2 objects", "same shape", "select all the", "pick the picture", "which of these", "choose the picture"]
P_CHECKBOX = ["i'm not a robot", "verify you are human", "verify you're human", "confirm you're not a robot", "confirm you are not a robot", "prove you are human", "complete the captcha", "verify you are not a robot", "are you a human"]
P_CF = ["checking your browser", "checking if the site connection is secure", "verifying you are human", "enable javascript and cookies to continue", "just a moment"]
P_CODE = ["enter the code we sent", "we sent you a code", "confirmation code", "verification code", "check your email", "enter the 6-digit code", "enter the code"]
P_2FA = ["authentication app", "authenticator", "two-factor", "2-step verification", "backup code", "login verification"]
P_PHONE = ["enter your phone number", "add a phone number", "verify your phone", "confirm your phone number", "phone number to continue"]
P_PASSWORD = ["enter your password", "confirm your password", "re-enter your password", "verify your password"]
P_UNUSUAL = ["unusual activity", "suspicious activity", "unusual login", "we've detected", "confirm it's you", "confirm it is you", "help us keep your account safe", "verify your identity", "confirm your identity"]
P_AGE = ["confirm your age", "verify your age", "age verification", "confirm you are over", "date of birth to continue"]
P_AGE_RESTRICTED = ["age-restricted", "age restricted", "this video may be inappropriate for some users"]
P_ERROR = ["something went wrong", "try reloading", "an error occurred", "something went wrong. try again", "this page is having a problem"]
P_CONSENT = ["before you continue to", "we use cookies", "accept all cookies", "reject all", "cookie preferences"]
P_SENSITIVE = ["potentially sensitive content", "sensitive content", "this post may contain sensitive"]
P_LOGIN_WALL = ["sign in", "log in", "sign up", "create account"]
P_GENERIC = ["verify", "robot", "human", "security check", "captcha", "blocked", "are you a bot", "automated"]
LOGIN_PATH_RE = re.compile(r"/(login|i/flow/login|account/login|i/flow/password_reset)(/.*)?")   # a whole path segment: /loginwall or /loginhelp is NOT a login page
LOGIN_HOST_PATH = ("accounts.google.com/signin", "accounts.google.com/v3/signin")
STOP_URL = ("/account/access", "/account/suspended")
APP_PATHS = {"home", "explore", "notifications", "messages", "search", "login", "logout", "settings", "compose", "i", "account", "tos", "privacy", "signup", "flow", "intent", "hashtag", "lists", "bookmarks"}


def _frames(snap):
    return [f for f in (snap.get("frames") or [])]


def _frame_findings(snap, ev):
    """Visible widgets from frame sources. Returns a list of (kind, provider)."""
    out = []
    for f in _frames(snap):
        src = (f.get("src") or "").lower()
        vis = bool(f.get("visible")) and (f.get("w") or 0) > 40 and (f.get("h") or 0) > 40
        if not src:
            continue
        if "recaptcha" in src:
            if "size=invisible" in src or ("anchor" in src and (f.get("w") or 0) <= 80 and (f.get("h") or 0) <= 80):
                out.append(("invisible_captcha_badge", "recaptcha")); ev.append(f"frame recaptcha invisible badge")
            elif vis and "bframe" in src:
                out.append(("captcha_image", "recaptcha")); ev.append("visible recaptcha challenge frame (bframe)")
            elif vis:
                out.append(("captcha_checkbox", "recaptcha")); ev.append("visible recaptcha anchor frame")
        elif "hcaptcha" in src and vis:
            kind = "captcha_image" if "challenge" in src else "captcha_checkbox"
            out.append((kind, "hcaptcha")); ev.append(f"visible hcaptcha frame ({kind})")
        elif ("challenges.cloudflare.com" in src or "turnstile" in src) and vis:
            out.append(("captcha_turnstile", "cloudflare_turnstile")); ev.append("visible Cloudflare Turnstile frame")
        elif any(k in src for k in ("arkoselabs", "funcaptcha", "arkose")) and vis:
            out.append(("arkose_puzzle", "arkose")); ev.append("visible Arkose frame")
        elif any(k in src for k in ("geo.captcha-delivery.com", "datadome")) and vis:
            out.append(("captcha_slider", "datadome")); ev.append("visible DataDome frame")
        elif "geetest" in src and vis:
            out.append(("captcha_slider", "geetest")); ev.append("visible GeeTest frame")
        elif any(k in src for k in ("captcha", "/challenge")) and vis:
            out.append(("unknown_challenge", "unknown_frame")); ev.append(f"visible frame with captcha-like source: {src[:80]}")
    return out


def _marker_findings(snap, ev):
    out = []
    for m in snap.get("markers") or []:
        ml = m.lower()
        if "visible" not in ml:
            continue
        if "g-recaptcha" in ml or "data-sitekey" in ml:
            out.append(("captcha_checkbox", "captcha_widget")); ev.append(f"visible widget element: {m[:70]}")
        elif "cf-turnstile" in ml or "cf-challenge" in ml:
            out.append(("captcha_turnstile", "cloudflare_turnstile")); ev.append(f"visible element: {m[:70]}")
        elif "geetest" in ml:
            out.append(("captcha_slider", "geetest")); ev.append(f"visible element: {m[:70]}")
        elif "px-captcha" in ml:
            out.append(("captcha_press_hold", "perimeterx")); ev.append(f"visible element: {m[:70]}")
        elif "captcha" in ml:
            out.append(("captcha_checkbox", "captcha_widget")); ev.append(f"visible element: {m[:70]}")
    return out


def classify(snap, own_handle="", status=None):
    """Identify what the page is showing. Returns None for a normal page, else
    {'kind','label','provider','policy','human','clears_when','evidence':[...],'others':[kinds],'blocking':bool}. Pure: a snapshot in, a finding out. Nothing here acts on the page."""
    snap = snap or {}
    url = (snap.get("url") or "").lower()
    title = norm(snap.get("title"))
    body_len = int(snap.get("body_len") or 0)
    short = body_len < 2500
    dialogs = [norm(d.get("text")) for d in (snap.get("dialogs") or [])]
    headings = [norm(h) for h in (snap.get("headings") or [])]
    region = " | ".join(dialogs + headings + ([norm(snap.get("body_head"))] if short else []) + [title])
    found, ev = [], []

    def add(kind, why, provider=""):
        found.append((kind, provider)); ev.append(why)

    path = re.sub(r"^https?://[^/]+", "", url).split("?")[0]
    seg = path.strip("/")
    # a single-segment path that is not an app page is somebody's profile: if it is not the known own handle, a suspended notice there is about THEM, never a reason to block our account
    viewing_other = bool(re.fullmatch(r"/([a-z0-9_]{1,15})/?", path)) and seg not in APP_PATHS and seg != (own_handle or "").lower().lstrip("@")

    # --- account state
    if any(u in url for u in STOP_URL):
        add("account_locked" if "access" in url else "account_suspended", f"url {path}")
    for kind, phrases in (("account_suspended", P_SUSPENDED), ("account_locked", P_LOCKED), ("account_restricted", P_RESTRICTED)):
        hit = _any(region, phrases)
        if hit:
            if viewing_other and kind == "account_suspended":
                add("viewed_profile_unavailable", f"'{hit[0]}' on another account's page {path}")
            else:
                add(kind, f"text '{hit[0]}'")
    # --- network and rate
    if status == 429:
        add("rate_limited", "HTTP 429")
    hit = _any(region, P_RATE)
    if hit and (short or dialogs):
        add("rate_limited", f"text '{hit[0]}'")
    if status == 403 and short:
        add("network_blocked", "HTTP 403 on a short page")
    hit = _any(region, P_NETBLOCK)
    if hit and short:
        add("network_blocked", f"text '{hit[0]}'")
    hit = _any(region, P_BOTSIGN)
    if hit:
        add("bot_check_signin", f"text '{hit[0]}'")
    hit = _any(region, P_TRAFFIC) or (["/sorry/"] if "/sorry/" in url else [])
    if hit:
        add("unusual_traffic", f"text/url '{hit[0]}'")
    # --- widgets (what is actually on screen)
    wf = _frame_findings(snap, ev) + _marker_findings(snap, ev)
    found.extend(wf)
    # --- widget-less captcha wording, only where a challenge would be
    hit = _any(region, P_HOLD)
    if hit:
        add("captcha_press_hold", f"text '{hit[0]}'", "perimeterx")
    hit = _any(region, P_SLIDER)
    if hit:
        add("captcha_slider", f"text '{hit[0]}'")
    hit = _any(region, P_IMAGES)
    if hit and (dialogs or short):
        add("captcha_image", f"text '{hit[0]}'")
    hit = _any(region, P_CHECKBOX)
    if hit:
        add("captcha_checkbox", f"text '{hit[0]}'")
    hit = _any(region, P_CF)
    if hit and (short or "just a moment" in title):
        add("interstitial_cloudflare", f"text/title '{hit[0]}'", "cloudflare")
    # --- verification
    input_ac = " ".join((i.get("ac") or "") + " " + (i.get("name") or "") + " " + (i.get("ph") or "") for i in (snap.get("inputs") or [])).lower()
    input_types = [(i.get("type") or "").lower() for i in (snap.get("inputs") or [])]
    if _any(region, P_2FA) and ("one-time-code" in input_ac or "code" in input_ac or _any(region, P_CODE)):
        add("verify_2fa", f"text '{_any(region, P_2FA)[0]}' and a code field")
    elif "one-time-code" in input_ac or (_any(region, P_CODE) and (short or dialogs)):
        add("verify_code", "code field" if "one-time-code" in input_ac else f"text '{_any(region, P_CODE)[0]}'")
    if _any(region, P_PHONE) or ("tel" in input_types and (short or dialogs)):
        add("verify_phone", "phone prompt or a phone field")
    if "password" in input_types and (short or dialogs):
        kind = "reauth_password" if (snap.get("has_timeline") or snap.get("logged_in_nav")) else "account_login_required"
        add(kind, "password field " + ("over a logged-in page" if kind == "reauth_password" else "on a login page"))
    elif _any(region, P_PASSWORD) and dialogs:
        add("reauth_password", f"text '{_any(region, P_PASSWORD)[0]}' in a dialog")
    hit = _any(region, P_UNUSUAL)
    if hit and (short or dialogs):
        add("account_unusual_activity", f"text '{hit[0]}'")
    hit = _any(region, P_AGE)
    if hit and (short or dialogs):
        add("age_gate", f"text '{hit[0]}'")
    if _any(region, P_AGE_RESTRICTED):
        add("age_restricted_content", "age-restricted wording")
    # --- login state
    if LOGIN_PATH_RE.fullmatch(path.rstrip("/") or "/") or any(h in url for h in LOGIN_HOST_PATH):
        add("account_login_required", f"url {path}")
    elif dialogs and (snap.get("login_button") and any(any(p in d for p in P_LOGIN_WALL) for d in dialogs) or any(re.search(r"\b(log|sign) in to\b", d) for d in dialogs)):
        add("login_wall_overlay", "dialog with a sign-in prompt")
    elif short and snap.get("login_button") and not snap.get("has_timeline"):
        add("account_login_required", "login button on a page with no timeline")
    # --- notes and transient errors
    if _any(region, P_SENSITIVE) and dialogs:
        add("sensitive_content_gate", "sensitive-content wording in a dialog")
    hit = _any(region, P_CONSENT)
    if hit and (dialogs or short):
        add("consent_wall", f"text '{hit[0]}'")
    hit = _any(region, P_ERROR)
    if hit and short:
        add("error_generic", f"text '{hit[0]}' on a short page")
    # --- anything that looks like a check but matched nothing
    kinds = {k for k, _ in found}
    if not (kinds - {"consent_wall", "sensitive_content_gate", "age_restricted_content", "invisible_captcha_badge", "viewed_profile_unavailable"}):
        hit = _any(region, P_GENERIC)
        if hit and ((short and body_len < 1500) or dialogs) and not snap.get("has_timeline"):
            add("unknown_challenge", f"generic wording '{hit[0]}' with no known pattern")
    if not found:
        return None
    ordered = sorted(set(found), key=lambda kp: SEVERITY.index(kp[0]) if kp[0] in SEVERITY else 99)
    kind, provider = ordered[0]
    c = CATALOG[kind]
    return {"kind": kind, "label": c["label"], "provider": provider or "", "policy": dict(c["policy"]), "human": list(c["human"]), "clears_when": c["clears_when"],
            "evidence": ev[:10], "others": [k for k, _ in ordered[1:]], "blocking": c["policy"]["action"] != "note", "url": snap.get("url", ""), "title": snap.get("title", "")}


def catalog_markdown():
    rows = ["| kind | what it is | the script | the human |", "|---|---|---|---|"]
    for k in SEVERITY:
        c = CATALOG[k]
        p = c["policy"]
        act = {"hold": "stops, alerts, waits for you (up to %ss)" % p.get("wait_s", 1800), "auto_wait": "waits %ss for the browser check, then holds" % p.get("wait_s"), "cooldown": "ends the session, rests %s min" % p.get("cooldown_min"),
               "stop": "blocks the profile" + (" for %sh" % p["block_hours"] if p.get("block_hours") else " until you lift it"), "retry": "reloads once, then rests %s min" % p.get("cooldown_min"), "note": "records and continues"}[p["action"]]
        rows.append(f"| `{k}` | {c['label']} | {act} | {' '.join(c['human'])} |")
    return "\n".join(rows)
