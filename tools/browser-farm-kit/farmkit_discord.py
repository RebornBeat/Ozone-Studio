"""farmkit_discord: post an announcement to a Discord server YOU OWN through a webhook, which is Discord's own supported way to let a program post into one channel.
No account is automated, no other server is touched, nothing is read from Discord, no browser or farm is involved. Standard library only.

What it will and will not do:
- It posts plain text to ONE channel. It never pings everyone: every payload carries allowed_mentions with nothing allowed, so @everyone, @here, roles and users are inert text.
- The webhook address is a secret (anyone holding it can post as the webhook). It is read from a file that only its owner can read (mode 600) or from an environment variable, is never
  printed or logged (`redact()` shows only the numeric id), and is never stored in a draft, a record or a result.
- It accepts only discord.com / discordapp.com webhook addresses (or loopback, for tests). A 429 (rate limit) is honoured, not fought: it waits the time Discord names (at most `max_wait`),
  retries a limited number of times, then stops and reports.
- It does not decide WHAT may be posted: the caller (a project's approval step) must pass only operator-approved, linted text. `post()` still refuses empty text, text over the limit, and
  anything that is not a plain string.

Discord's rules about automation (official bot / webhook features on a server you own; no automated user accounts) and the minimum age (13) are claims to verify on Discord's own pages.
"""
import json
import os
import re
import stat
import time
import urllib.error
import urllib.request

MAX_CONTENT = 2000
HOSTS = ("discord.com", "ptb.discord.com", "canary.discord.com", "discordapp.com")
HOOK_RE = re.compile(r"https://(?P<host>[a-z.]+)/api/webhooks/(?P<id>[0-9]{15,25})/(?P<token>[A-Za-z0-9._-]{20,200})")
LOOPBACK_RE = re.compile(r"http://(127\.0\.0\.1|localhost):[0-9]{2,5}/api/webhooks/(?P<id>[0-9]{15,25})/(?P<token>[A-Za-z0-9._-]{8,200})")
USER_AGENT = "farmkit-discord/1.0 (announcement webhook)"


class WebhookError(Exception):
    """Anything that stops a post. The message never contains the webhook address."""


class RateLimited(WebhookError):
    def __init__(self, retry_after):
        super().__init__(f"Discord asked to wait {retry_after:.1f} s")
        self.retry_after = retry_after


def parse_webhook(url, allow_loopback=False):
    """(kind, id) for an acceptable webhook address, else WebhookError. kind is 'discord' or 'loopback'."""
    u = (url or "").strip()
    m = HOOK_RE.fullmatch(u)
    if m and m.group("host") in HOSTS:
        return "discord", m.group("id")
    if allow_loopback:
        m = LOOPBACK_RE.fullmatch(u)
        if m:
            return "loopback", m.group("id")
    raise WebhookError("that is not a Discord webhook address (https://discord.com/api/webhooks/<id>/<token>)")


def redact(url):
    """Safe to print: only the webhook's numeric id."""
    m = re.search(r"/api/webhooks/([0-9]{15,25})/", url or "")
    return f"discord webhook {m.group(1)}" if m else "discord webhook (unrecognised)"


def load_webhook(file_path=None, env_name="FK_DISCORD_WEBHOOK", allow_loopback=False):
    """Read the webhook address from the environment, else from a file readable by its owner only. Never returns an address from a file other users can read."""
    url = os.environ.get(env_name, "").strip()
    if not url and file_path:
        try:
            st = os.stat(file_path)
        except FileNotFoundError:
            raise WebhookError(f"no webhook configured: set {env_name} or put the address in {file_path} (mode 600)")
        if st.st_mode & (stat.S_IRWXG | stat.S_IRWXO):
            raise WebhookError(f"{file_path} can be read by other users: run  chmod 600 {file_path}")
        with open(file_path, encoding="utf-8") as f:
            url = f.read().strip()
    if not url:
        raise WebhookError(f"no webhook configured: set {env_name} or put the address in a file readable only by you")
    parse_webhook(url, allow_loopback)
    return url


def build_payload(content, username=None):
    if not isinstance(content, str) or not content.strip():
        raise WebhookError("nothing to post")
    if len(content) > MAX_CONTENT:
        raise WebhookError(f"the message is {len(content)} characters; a Discord message holds {MAX_CONTENT}")
    p = {"content": content, "allowed_mentions": {"parse": []}}  # nothing is pinged, ever
    if username:
        p["username"] = str(username)[:80]
    return p


def _post_once(url, payload, timeout, opener):
    req = urllib.request.Request(url + ("&" if "?" in url else "?") + "wait=true", data=json.dumps(payload).encode(), method="POST",
                                 headers={"Content-Type": "application/json", "User-Agent": USER_AGENT})
    try:
        with (opener or urllib.request.urlopen)(req, timeout=timeout) as r:
            body = r.read().decode("utf-8", "replace")
            try:
                return json.loads(body) if body.strip() else {}
            except ValueError:
                return {}
    except urllib.error.HTTPError as e:
        raw = e.read().decode("utf-8", "replace") if hasattr(e, "read") else ""
        if e.code == 429:
            ra = 1.0
            try:
                ra = float(json.loads(raw).get("retry_after", ra))
            except Exception:
                try:
                    ra = float(e.headers.get("Retry-After", ra))
                except Exception:
                    pass
            raise RateLimited(ra)
        if e.code in (401, 404):
            raise WebhookError(f"Discord says the webhook does not exist or was deleted (HTTP {e.code}): create a new one in the channel settings")
        raise WebhookError(f"Discord refused the post (HTTP {e.code})")
    except urllib.error.URLError as e:
        raise WebhookError(f"could not reach Discord: {e.reason}")


def post(url, content, *, username=None, allow_loopback=False, timeout=10, retries=2, max_wait=30.0, sleep=time.sleep, opener=None):
    """Post one message. Returns {"id": message id or "", "channel_id": ..., "webhook": "discord webhook <id>"}. Raises WebhookError (never with the address in it)."""
    parse_webhook(url, allow_loopback)
    payload = build_payload(content, username)
    waited = 0.0
    for attempt in range(retries + 1):
        try:
            r = _post_once(url, payload, timeout, opener)
            return {"id": str(r.get("id", "")), "channel_id": str(r.get("channel_id", "")), "webhook": redact(url)}
        except RateLimited as e:
            if attempt >= retries or waited + e.retry_after > max_wait:
                raise WebhookError(f"rate limited by Discord: it asked for {e.retry_after:.1f} s and the limit on waiting here is {max_wait:.0f} s; try again later")
            sleep(e.retry_after + 0.25)
            waited += e.retry_after + 0.25
    raise WebhookError("gave up after rate limiting")  # unreachable; keeps the function total
