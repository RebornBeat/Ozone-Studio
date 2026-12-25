"""A tiny local site for testing farm scripts and the challenge identifier WITHOUT touching any real platform (part of tools/browser-farm-kit). Run:  python3 -B -I tools/browser-farm-kit/fixture_site/serve.py [port]   (binds 127.0.0.1 only; default 8765).
Pages: /list (posts with status links), /post/<n>, /analytics (a table + export link), /challenge (a FAKE challenge widget that stays until the operator clicks 'I have completed it' — it tests detection, the hold, `resume`).
Nothing here answers anything: the fake widget has no logic except the operator's button. For a project's scripts to reach it, that project must allow 127.0.0.1 and localhost in its own host allowlist (Fandom-X: data/state/allowed_hosts.json). UNRUN (2026-12-24).
"""
import http.server
import json
import sys

STATE = {"challenge_cleared": False, "hits": []}
POSTS = [(i, f"Fixture post {i}: patch {i}.0 notes for the demo game", 100 * i, 10 * i, 5 * i) for i in range(1, 9)]


def page(title, body):
    return f"<!doctype html><html><head><title>{title}</title></head><body>{body}</body></html>".encode()



LONG = "<p>" + ("Ordinary timeline filler text about the game, patch notes, drops and events. " * 40) + "</p>"
IF = lambda src, w, h: f'<iframe src="/c/frame?{src}" width="{w}" height="{h}" style="border:1px solid #888"></iframe>'
# path -> (status, title, body). EXPECT in live/selftest.py lists the kind each must be identified as. The fake widgets answer nothing.
CPAGES = {
    "/c/slider": (200, "Verify", "<h1>Security check</h1><p>Drag the slider to complete the puzzle</p>"),
    "/c/hold": (200, "Verify", "<h1>Almost there</h1><p>Press and hold the button until it completes</p>"),
    "/c/image": (200, "Verify", '<div role="dialog" aria-modal="true" style="width:500px;height:400px"><p>Select all images with traffic lights</p><button>Verify</button></div>' + LONG),
    "/c/checkbox": (200, "Verify", "<h1>One more step</h1><p>Please verify you are human</p>"),
    "/c/recaptcha_image": (200, "Verify", "<h1>Check</h1>" + IF("recaptcha/api2/bframe", 400, 580)),
    "/c/recaptcha_box": (200, "Verify", "<h1>Check</h1>" + IF("recaptcha/api2/anchor", 304, 78)),
    "/c/recaptcha_badge": (200, "Home", LONG + IF("recaptcha/api2/anchor&size=invisible", 256, 60)),
    "/c/hcaptcha": (200, "Verify", "<h1>Check</h1>" + IF("hcaptcha.com/captcha/v1/challenge", 400, 500)),
    "/c/turnstile": (200, "Verify", "<h1>Check</h1>" + IF("challenges.cloudflare.com/turnstile/v0", 300, 70).replace('height="70"', 'height="65"')),
    "/c/arkose": (200, "Authenticate", "<h1>Authenticate</h1>" + IF("client-api.arkoselabs.com/fc/", 330, 350)),
    "/c/cloudflare": (200, "Just a moment...", "<h1>Checking your browser before accessing the site</h1><script>setTimeout(()=>location.href='/list', 6000)</script>"),
    "/c/code": (200, "Verify", '<h1>Check your email</h1><p>Enter the code we sent</p><input autocomplete="one-time-code" name="code">'),
    "/c/twofa": (200, "Verify", '<h1>Two-factor authentication</h1><p>Enter the code from your authentication app</p><input autocomplete="one-time-code" name="code">'),
    "/c/phone": (200, "Verify", '<h1>Verify your phone</h1><p>Enter your phone number</p><input type="tel" name="phone">'),
    "/c/reauth": (200, "Home", '<article>a post</article><div role="dialog" aria-modal="true"><p>Enter your password to continue</p><input type="password"></div>' + LONG),
    "/c/loginwall": (200, "Home", '<article>a post</article><div role="dialog" aria-modal="true"><h2>Sign in to X</h2><a data-testid="loginButton" href="/c/loginwall">Log in</a><button>Create account</button></div>' + LONG),
    "/c/unusual": (200, "Check", "<h1>Help us keep your account safe</h1><p>We've detected unusual activity. Confirm it's you.</p>"),
    "/c/age": (200, "Age", "<h1>Confirm your age</h1><p>Enter your date of birth to continue</p>"),
    "/c/locked": (200, "Locked", "<h1>Your account has been locked</h1>"),
    "/c/suspended": (200, "Suspended", "<h1>Your account is suspended</h1>"),
    "/c/restricted": (200, "Notice", "<h1>Your account is temporarily restricted</h1>"),
    "/c/ratelimit": (429, "Error", "<h1>Rate limit exceeded</h1>"),
    "/c/forbidden": (403, "Denied", "<h1>Access denied</h1><p>Error 1020</p>"),
    "/c/botsignin": (200, "Video", "<h1>Sign in to confirm you\u2019re not a bot</h1>"),
    "/c/traffic": (200, "Sorry", "<h1>Our systems have detected unusual traffic from your computer network.</h1>"),
    "/c/error": (200, "Error", "<h1>Something went wrong. Try reloading.</h1>"),
    "/c/consent": (200, "Consent", '<div role="dialog" aria-modal="true"><p>Before you continue to the site, we use cookies</p><button>Reject all</button><button>Accept all</button></div>' + LONG),
    "/c/sensitive": (200, "Post", '<div role="dialog" aria-modal="true"><p>This post may contain potentially sensitive content</p><button>View</button></div>' + LONG),
    "/c/unknown": (200, "Hold on", "<h1>Security check required</h1><p>Your request looks automated.</p>"),
    # false-positive guards: content that merely MENTIONS challenges, and a normal page. These must be identified as NOTHING.
    "/c/noise": (200, "Home / X", '<article data-testid="tweet"><p>lol the site asked me to "press and hold" and "verify you are human" again, I\'m not a robot, select all images, rate limit exceeded, account suspended</p></article>' + LONG),
    "/c/normal": (200, "Fixture", LONG),
}


class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a):
        STATE["hits"].append(self.path)

    def send(self, code, data, ctype="text/html; charset=utf-8", headers=None):
        self.send_response(code)
        self.send_header("Content-Type", ctype)
        for k, v in (headers or {}).items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(data)

    def do_GET(self):
        p = self.path.split("?")[0]
        if p in ("/", "/list"):
            rows = "".join(f'<article><a href="/post/{i}">post {i}</a><p>{t}</p><span>{v} views</span> <span>{l} likes</span> <span>{r} reposts</span></article>' for i, t, v, l, r in POSTS)
            self.send(200, page("Fixture list", f"<h1>Fixture list</h1>{rows}"))
        elif p.startswith("/post/"):
            n = int(p.rsplit("/", 1)[1] or 1)
            t = next((x for x in POSTS if x[0] == n), POSTS[0])
            self.send(200, page(f"Post {n}", f"<h1>{t[1]}</h1><p>{t[2]} views</p>"))
        elif p == "/analytics":
            self.send(200, page("Fixture analytics", '<h1>Referrals</h1><table><tr><th>source</th><th>sessions</th></tr><tr><td>x</td><td>42</td></tr></table><a id="export" href="/export.csv" download>Export</a>'))
        elif p == "/export.csv":
            self.send(200, b"source,sessions,signups\nx,42,3\n", "text/csv", {"Content-Disposition": "attachment; filename=export.csv"})
        elif p == "/challenge":
            if STATE["challenge_cleared"]:
                self.send(200, page("Fixture", "<h1>All clear</h1><p>Welcome back.</p>"))
            else:
                self.send(200, page("Fixture check", '<meta http-equiv="refresh" content="3"><h1>Please verify</h1><div class="g-recaptcha" data-sitekey="FIXTURE-NOT-REAL"></div><p>Verify you are human to continue</p>'
                                    '<form method="POST" action="/clear"><button id="operator-done">I have completed it (operator only)</button></form>'))
        elif p == "/form":
            self.send(200, page("Fixture form", '<h1>Join the demo</h1><form method="POST" action="/form"><label>Search term <input name="q" placeholder="What are you looking for?"></label><br>'
                                '<label>Display name <input name="display_name" autocomplete="name"></label><br><label>Email <input type="email" name="email"></label><br>'
                                '<label>Password <input type="password" name="pw"></label><br>'
                                '<label>Region <select name="region"><option>Europe</option><option>Americas</option></select></label><br>'
                                '<label><input type="checkbox" name="agree"> I agree</label><br><button type="submit" data-testid="continue">Continue</button></form>'))
        elif p == "/form/verify":
            self.send(200, page("Verify", '<meta http-equiv="refresh" content="8;url=/form/done"><h1>Check your email</h1><p>Enter the code we sent</p><form method="POST" action="/form/verify"><label>Verification code <input name="code" autocomplete="one-time-code"></label><br>'
                                '<button type="submit" data-testid="verify">Verify</button></form>'))
        elif p == "/form/done":
            self.send(200, page("Done", '<h1>Thanks</h1><p>The demo form was submitted.</p><a href="/like" data-testid="next">Next</a>'))
        elif p == "/like":
            self.send(200, page("Like demo", '<h1>A post</h1><p>Fixture post body.</p><button data-testid="like" aria-label="Like" onclick="this.textContent=\'Liked\';this.setAttribute(\'aria-label\',\'Liked\')">Like</button>'))
        elif p == "/c/frame":
            self.send(200, page("frame", "<p>fake widget frame (no logic)</p>"))
        elif p in CPAGES:
            code, title, body = CPAGES[p]
            self.send(code, page(title, body))
        elif p == "/reset":
            STATE["challenge_cleared"] = False
            self.send(200, b"reset", "text/plain")
        elif p == "/hits":
            self.send(200, json.dumps(STATE["hits"][-50:]).encode(), "application/json")
        else:
            self.send(404, page("Not found", "<h1>404</h1>"))

    def do_POST(self):
        if self.path == "/form":
            n = int(self.headers.get("Content-Length") or 0)
            self.rfile.read(n)  # the fixture never stores or echoes what was typed
            self.send(303, b"", headers={"Location": "/form/verify"})
        elif self.path == "/form/verify":
            n = int(self.headers.get("Content-Length") or 0)
            self.rfile.read(n)
            self.send(303, b"", headers={"Location": "/form/done"})
        elif self.path == "/clear":
            STATE["challenge_cleared"] = True
            self.send(303, b"", headers={"Location": "/challenge"})
        else:
            self.send(404, b"")


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    print(f"fixture site on http://127.0.0.1:{port}/  (Ctrl-C to stop)")
    http.server.ThreadingHTTPServer(("127.0.0.1", port), H).serve_forever()
