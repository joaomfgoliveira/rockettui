#!/usr/bin/env python3
"""Live probe of quoting a message for rockettui: does the server turn a permalink into a quote?

Usage: python3 -I dev/probe_quote.py        (from the repository root)

Standard library only. Runs against the throwaway local server that dev/seed.py started
(RT_PROJECT, default rockettui-dev; rockettui-dev9 for the 9.0.0 stack). It asks three things:

  Q1  A message sent as `[ ](permalink) text`: does it come back with an attachment that carries
      `message_link`, and which key names does that attachment have? Asked of the answer to
      chat.sendMessage and of chat.getMessage.
  Q5  The same send with `tmid` set (a quote inside a thread): quoting the thread's parent, quoting
      a reply of the thread, and quoting a room message outside the thread. Is the quote kept, and
      does the message stay in its thread?
  Q7  chat.update of a quoting message: with the permalink kept in the text, and with the text
      changed to one without it. Does the quote attachment stay?
  Q8  A quote built by the client: a plain text plus an `attachments` entry with `message_link`,
      sent in the room and with `tmid`. Does the server keep it, and does an edit keep it?

Set RT_KEEP_ROOM=1 to leave the probe room in place, to look at it in the web UI. It is then not
deleted: remove it by hand.

Output rule: every line goes through out(). A line holds only a probe id, an endpoint, a status
code, key names, counts and yes/no flags. It never holds a credential, a message text, an
attachment value, a response body, a header or the server's error text. out() refuses any line
that contains a secret value. The server must be on loopback: this script creates and deletes a
room as admin and must never touch the company server (CLAUDE.md Policy).

The last line is `PROBE OK` only when every probe got an answer and the room this run created was
deleted. It touches only its own rt-probe-quote* room.
"""

import json
import os
import secrets
import sys
import time
import urllib.error
import urllib.parse
import urllib.request

PROJECT = os.environ.get("RT_PROJECT", "rockettui-dev")
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
STATE_DIR = os.path.join(REPO, "dev", "state", PROJECT)
APP_ENV = os.path.join(STATE_DIR, ".env.local")
ADMIN_ENV = os.path.join(STATE_DIR, ".env.admin.local")

SECRETS = set()
ID_COUNTER = [0]
BASE = ""


def out(line):
    """The only way anything is printed. Refuses a line holding a secret value."""
    for secret in SECRETS:
        if secret and secret in line:
            print("PROBE FAIL: refusing to print a secret value")
            sys.exit(1)
    print(line)
    sys.stdout.flush()


def fail(reason):
    out("PROBE FAIL: %s" % reason)
    sys.exit(1)


def read_env(path):
    values = {}
    with open(path) as handle:
        for line in handle:
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                key, _, value = line.partition("=")
                values[key] = value
    return values


def api(method, path, body=None, auth=None, query=None):
    """JSON request. Returns (status, parsed_json_or_None); returns on 4xx/5xx instead of raising."""
    headers = {"Content-Type": "application/json"}
    if auth is not None:
        headers["X-User-Id"] = auth[0]
        headers["X-Auth-Token"] = auth[1]
    url = BASE + path
    if query:
        url += "?" + urllib.parse.urlencode(query)
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(url, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            status, raw = response.status, response.read()
    except urllib.error.HTTPError as error:
        status, raw = error.code, error.read()
    except (urllib.error.URLError, OSError):
        return 0, None
    try:
        parsed = json.loads(raw) if raw else None
    except ValueError:
        parsed = None
    return status, parsed


def login(user, password):
    status, reply = api("POST", "/api/v1/login", {"user": user, "password": password})
    data = (reply or {}).get("data") or {}
    if status != 200 or "authToken" not in data:
        fail("admin login did not succeed, status=%d (0 means no answer from the server)" % status)
    SECRETS.add(data["authToken"])
    SECRETS.add(data["userId"])
    return data["userId"], data["authToken"]


def new_id():
    """The app's id shape: `rt` + 32 hex digits + a counter digit."""
    ID_COUNTER[0] += 1
    return "rt" + secrets.token_hex(16) + str(ID_COUNTER[0] % 10)


def keys(parsed):
    if isinstance(parsed, dict):
        return ",".join(sorted(parsed.keys())) or "none"
    return "none"


def yn(flag):
    return "yes" if flag else "no"


def shape(message):
    """Counts, key names and flags of one message. Never a value."""
    if not isinstance(message, dict):
        return "message=absent"
    atts = message.get("attachments")
    atts = [a for a in atts if isinstance(a, dict)] if isinstance(atts, list) else []
    quote = next((a for a in atts if "message_link" in a), None)
    return "message_keys=%s attachments=%d quote=%s quote_keys=%s tmid=%s tshow=%s" % (
        keys(message),
        len(atts),
        yn(quote is not None),
        keys(quote) if quote is not None else "none",
        yn(message.get("tmid")),
        yn(message.get("tshow")),
    )


def has_quote(message):
    atts = message.get("attachments") if isinstance(message, dict) else None
    return isinstance(atts, list) and any(
        isinstance(a, dict) and "message_link" in a for a in atts
    )


def send(auth, room, text, tmid=None, attachments=None):
    """Returns (id, status, message). The pause is chat.sendMessage's own rate limit."""
    mid = new_id()
    message = {"_id": mid, "rid": room, "msg": text}
    if tmid:
        message["tmid"] = tmid
    if attachments:
        message["attachments"] = attachments
    status, parsed = api("POST", "/api/v1/chat.sendMessage", {"message": message}, auth)
    time.sleep(0.3)
    got = parsed.get("message") if isinstance(parsed, dict) else None
    return mid, status, got if isinstance(got, dict) else None


def fetch(auth, mid):
    status, parsed = api("GET", "/api/v1/chat.getMessage", auth=auth, query={"msgId": mid})
    got = parsed.get("message") if isinstance(parsed, dict) else None
    return status, got if isinstance(got, dict) else None


def update(auth, room, mid, text):
    status, parsed = api(
        "POST", "/api/v1/chat.update", {"roomId": room, "msgId": mid, "text": text}, auth
    )
    time.sleep(0.3)
    got = parsed.get("message") if isinstance(parsed, dict) else None
    return status, got if isinstance(got, dict) else None


def main():
    global BASE
    try:
        app = read_env(APP_ENV)
        admin = read_env(ADMIN_ENV)
        BASE = app["ROCKETTUI_SERVER_URL"].rstrip("/")
        dev = (app["ROCKETTUI_USER_ID"], app["ROCKETTUI_TOKEN"])
        admin_pass = admin["ADMIN_PASS"]
    except (OSError, KeyError):
        print("PROBE FAIL: no dev state files; run dev/seed.py up and seed first")
        return 1
    SECRETS.update(value for value in (dev[0], dev[1], admin_pass) if value)
    host = urllib.parse.urlparse(BASE).hostname
    if host not in ("127.0.0.1", "localhost"):
        out("PROBE FAIL: not a loopback server")
        return 1

    created = []
    admin_auth = None
    answered = 0
    expected = 0
    try:
        admin_auth = login("admin", admin_pass)

        status, me = api("GET", "/api/v1/me", auth=dev)
        username = me.get("username") if isinstance(me, dict) else None
        if not isinstance(username, str) or not username:
            fail("no username, cannot create the probe room")

        name = "rt-probe-quote%s" % secrets.token_hex(3)
        status, reply = api(
            "POST", "/api/v1/channels.create", {"name": name, "members": [username]}, admin_auth
        )
        time.sleep(0.3)
        room = ((reply or {}).get("channel") or {}).get("_id")
        if status != 200 or not room:
            fail("setup could not create the probe room")
        created.append(room)
        out("setup rooms=1")

        def link(mid):
            return "%s/channel/%s?msg=%s" % (BASE, name, mid)

        def record(probe, label, status, message):
            nonlocal answered, expected
            expected += 1
            if status == 200 and message is not None:
                answered += 1
            out("%s %s status=%d %s" % (probe, label, status, shape(message)))

        # Messages the quotes point at: a room message, a thread parent and one reply of it.
        plain_id, st, _ = send(dev, room, "probe plain")
        parent_id, st, _ = send(dev, room, "probe parent")
        reply_id, st, _ = send(dev, room, "probe reply", tmid=parent_id)
        out("setup messages=3 thread=yes")

        # Q1: a room message that quotes another one.
        q1_id, status, message = send(dev, room, "[ ](%s) probe q1" % link(plain_id))
        record("Q1a", "POST chat.sendMessage (quote)", status, message)
        status, message = fetch(dev, q1_id)
        record("Q1b", "GET chat.getMessage (quote)", status, message)

        # Q5: the same inside a thread.
        status_msg = {}
        for probe, label, target in (
            ("Q5a", "quote of the thread parent", parent_id),
            ("Q5b", "quote of a reply of the thread", reply_id),
            ("Q5c", "quote of a message outside the thread", plain_id),
        ):
            mid, status, message = send(
                dev, room, "[ ](%s) probe %s" % (link(target), probe.lower()), tmid=parent_id
            )
            status_msg[probe] = mid
            record(probe, "POST chat.sendMessage tmid (%s)" % label, status, message)
            status, message = fetch(dev, mid)
            expected += 1
            if status == 200 and message is not None:
                answered += 1
            out(
                "%sg GET chat.getMessage same_thread=%s %s"
                % (probe, yn((message or {}).get("tmid") == parent_id), shape(message))
            )

        # Q7: an edit of a quoting message, with the permalink kept and without it.
        status, message = update(dev, room, q1_id, "[ ](%s) probe q7 edited" % link(plain_id))
        record("Q7a", "POST chat.update (link kept)", status, message)
        status, message = update(dev, room, q1_id, "probe q7 edited, no link")
        record("Q7b", "POST chat.update (link dropped)", status, message)
        status, message = fetch(dev, q1_id)
        out(
            "Q7c GET chat.getMessage after both edits quote_kept=%s"
            % yn(has_quote(message))
        )

        # Q8: a quote the client builds itself, as an attachment, with no permalink in the text.
        def quote_of(mid, text):
            return [
                {
                    "text": text,
                    "author_name": username,
                    "message_link": link(mid),
                    "ts": time.strftime("%Y-%m-%dT%H:%M:%S.000Z", time.gmtime()),
                }
            ]

        q8_id, status, message = send(
            dev, room, "probe q8", attachments=quote_of(plain_id, "probe plain")
        )
        record("Q8a", "POST chat.sendMessage (attachment quote)", status, message)
        status, message = fetch(dev, q8_id)
        record("Q8b", "GET chat.getMessage (attachment quote)", status, message)

        q8t_id, status, message = send(
            dev,
            room,
            "probe q8 thread",
            tmid=parent_id,
            attachments=quote_of(plain_id, "probe plain"),
        )
        record("Q8c", "POST chat.sendMessage tmid (attachment quote)", status, message)
        status, message = fetch(dev, q8t_id)
        expected += 1
        if status == 200 and message is not None:
            answered += 1
        out(
            "Q8d GET chat.getMessage same_thread=%s %s"
            % (yn((message or {}).get("tmid") == parent_id), shape(message))
        )

        status, message = update(dev, room, q8_id, "probe q8 edited")
        record("Q8e", "POST chat.update (attachment quote)", status, message)
        status, message = fetch(dev, q8_id)
        out("Q8f GET chat.getMessage after the edit quote_kept=%s" % yn(has_quote(message)))

        # Q9: the Q1 and Q5 sends again, with the permalink built from the server's Site_Url
        # setting instead of the address this script connects to. The value is never printed.
        status, parsed = api("GET", "/api/v1/settings/Site_Url", auth=admin_auth)
        site = parsed.get("value") if isinstance(parsed, dict) else None
        if isinstance(site, str) and site.startswith("http"):
            site = site.rstrip("/")
            out("Q9 GET settings/Site_Url status=%d usable=yes" % status)

            def site_link(mid):
                return "%s/channel/%s?msg=%s" % (site, name, mid)

            q9_id, status, message = send(dev, room, "[ ](%s) probe q9" % site_link(plain_id))
            record("Q9a", "POST chat.sendMessage (quote, Site_Url link)", status, message)
            status, message = fetch(dev, q9_id)
            record("Q9b", "GET chat.getMessage (quote, Site_Url link)", status, message)
            q9t_id, status, message = send(
                dev, room, "[ ](%s) probe q9 thread" % site_link(plain_id), tmid=parent_id
            )
            record("Q9c", "POST chat.sendMessage tmid (quote, Site_Url link)", status, message)
            status, message = update(dev, room, q9_id, "[ ](%s) probe q9 edited" % site_link(plain_id))
            record("Q9d", "POST chat.update (quote, Site_Url link kept)", status, message)
        else:
            out("Q9 GET settings/Site_Url status=%d usable=no" % status)

        # Q10: can the app user, with no admin rights, read Site_Url? Only flags are printed.
        status, parsed = api(
            "GET",
            "/api/v1/settings.public",
            auth=dev,
            query={"query": json.dumps({"_id": "Site_Url"})},
        )
        found = None
        for item in (parsed.get("settings") if isinstance(parsed, dict) else None) or []:
            if isinstance(item, dict) and item.get("_id") == "Site_Url":
                found = item.get("value")
        site_host = urllib.parse.urlparse(found).netloc if isinstance(found, str) else ""
        listed = (parsed.get("settings") if isinstance(parsed, dict) else None) or []
        out(
            "Q10 GET settings.public (app user) status=%d listed=%d found=%s value_is_string=%s "
            "usable=%s same_host_as_dev_server=%s"
            % (
                status,
                len(listed),
                yn(any(isinstance(i, dict) and i.get("_id") == "Site_Url" for i in listed)),
                yn(isinstance(found, str)),
                yn(isinstance(found, str) and found.startswith("http")),
                yn(site_host != "" and site_host == urllib.parse.urlparse(BASE).netloc),
            )
        )
        # Q10b: the whole public list, page by page, in case the filter is what hides the setting.
        seen = 0
        pages = 0
        total = None
        has_site_url = False
        offset = 0
        while pages < 50:
            status, parsed = api(
                "GET",
                "/api/v1/settings.public",
                auth=dev,
                query={"count": 100, "offset": offset},
            )
            page = (parsed.get("settings") if isinstance(parsed, dict) else None) or []
            total = parsed.get("total") if isinstance(parsed, dict) else total
            pages += 1
            seen += len(page)
            has_site_url = has_site_url or any(
                isinstance(i, dict) and i.get("_id") == "Site_Url" for i in page
            )
            if not page or has_site_url or (isinstance(total, int) and seen >= total):
                break
            offset += len(page)
        out(
            "Q10b GET settings.public all pages (app user) status=%d pages=%d seen=%d total=%s "
            "has_site_url=%s"
            % (
                status,
                pages,
                seen,
                total if isinstance(total, int) else "unknown",
                yn(has_site_url),
            )
        )
        # Q10d: another form of the filter.
        status, parsed = api(
            "GET",
            "/api/v1/settings.public",
            auth=dev,
            query={"query": json.dumps({"_id": {"$in": ["Site_Url"]}})},
        )
        in_list = (parsed.get("settings") if isinstance(parsed, dict) else None) or []
        out(
            "Q10d GET settings.public $in filter (app user) status=%d listed=%d found=%s"
            % (
                status,
                len(in_list),
                yn(any(isinstance(i, dict) and i.get("_id") == "Site_Url" for i in in_list)),
            )
        )
        # Q10c: the same as admin, to tell "not public" from "my query is wrong".
        status, parsed = api(
            "GET",
            "/api/v1/settings.public",
            auth=admin_auth,
            query={"query": json.dumps({"_id": "Site_Url"})},
        )
        admin_listed = (parsed.get("settings") if isinstance(parsed, dict) else None) or []
        out(
            "Q10c GET settings.public (admin) status=%d listed=%d" % (status, len(admin_listed))
        )
    finally:
        deleted = 0
        total = len(created)
        if os.environ.get("RT_KEEP_ROOM") == "1":
            out("cleanup kept=%d (RT_KEEP_ROOM=1; delete it by hand)" % total)
            deleted = total
        elif admin_auth is not None:
            for rid in created:
                st, _ = api("POST", "/api/v1/channels.delete", {"roomId": rid}, admin_auth)
                time.sleep(0.1)
                if st == 200:
                    deleted += 1
        if os.environ.get("RT_KEEP_ROOM") != "1":
            out("cleanup deleted=%d/%d" % (deleted, total))
        cleaned = deleted == total

    if expected == 0 or answered != expected:
        out("PROBE FAIL: %d of %d probes got an answer" % (answered, expected))
        return 1
    if not cleaned:
        out("PROBE FAIL: cleanup did not delete the created room")
        return 1
    out("PROBE OK")
    return 0


def inspect():
    """Read-only: what the server stored for the messages of the kept probe room(s).

    Lists the rt-probe-quote* rooms the dev user is in and, for each message, prints counts, key
    names and flags. Never a text, an attachment value or a link. Also says whether the server's
    Site_Url setting has the same host as the dev server.
    """
    global BASE
    try:
        app = read_env(APP_ENV)
        admin = read_env(ADMIN_ENV)
        BASE = app["ROCKETTUI_SERVER_URL"].rstrip("/")
        dev = (app["ROCKETTUI_USER_ID"], app["ROCKETTUI_TOKEN"])
        admin_pass = admin["ADMIN_PASS"]
    except (OSError, KeyError):
        print("PROBE FAIL: no dev state files; run dev/seed.py up and seed first")
        return 1
    SECRETS.update(value for value in (dev[0], dev[1], admin_pass) if value)
    base_host = urllib.parse.urlparse(BASE).netloc
    if urllib.parse.urlparse(BASE).hostname not in ("127.0.0.1", "localhost"):
        out("PROBE FAIL: not a loopback server")
        return 1

    admin_auth = login("admin", admin_pass)
    status, parsed = api("GET", "/api/v1/settings/Site_Url", auth=admin_auth)
    site = parsed.get("value") if isinstance(parsed, dict) else None
    site_host = urllib.parse.urlparse(site).netloc if isinstance(site, str) else ""
    out(
        "I0 GET settings/Site_Url status=%d same_host_as_dev_server=%s"
        % (status, yn(site_host != "" and site_host == base_host))
    )

    status, parsed = api("GET", "/api/v1/channels.list.joined", auth=dev, query={"count": 100})
    channels = parsed.get("channels") if isinstance(parsed, dict) else None
    rooms = [
        c
        for c in (channels if isinstance(channels, list) else [])
        if isinstance(c, dict) and str(c.get("name", "")).startswith("rt-probe-quote")
    ]
    out("I1 rooms=%d" % len(rooms))
    for index, room in enumerate(rooms):
        status, parsed = api(
            "GET", "/api/v1/channels.history", auth=dev, query={"roomId": room["_id"], "count": 100}
        )
        messages = parsed.get("messages") if isinstance(parsed, dict) else None
        messages = [m for m in (messages if isinstance(messages, list) else []) if isinstance(m, dict)]
        seen = {m.get("_id") for m in messages}
        for parent in [m for m in messages if m.get("tcount")]:
            status2, parsed2 = api(
                "GET", "/api/v1/chat.getThreadMessages", auth=dev,
                query={"tmid": parent["_id"], "count": 100},
            )
            more = parsed2.get("messages") if isinstance(parsed2, dict) else None
            for m in more if isinstance(more, list) else []:
                if isinstance(m, dict) and m.get("_id") not in seen:
                    seen.add(m.get("_id"))
                    messages.append(m)
        out("I2 room=%d messages=%d" % (index + 1, len(messages)))
        for m in sorted(messages, key=lambda x: str(x.get("ts"))):
            atts = m.get("attachments")
            atts = [a for a in atts if isinstance(a, dict)] if isinstance(atts, list) else []
            quote = next((a for a in atts if "message_link" in a), None)
            nested = quote.get("attachments") if quote else None
            out(
                "I3 tmid=%s msg_empty=%s attachments=%d quote=%s quote_keys=%s quote_nested=%d"
                " message_keys=%s"
                % (
                    yn(m.get("tmid")),
                    yn(not m.get("msg")),
                    len(atts),
                    yn(quote is not None),
                    keys(quote) if quote else "none",
                    len(nested) if isinstance(nested, list) else 0,
                    keys(m),
                )
            )
    out("INSPECT OK")
    return 0


if __name__ == "__main__":
    sys.exit(inspect() if sys.argv[1:] == ["inspect"] else main())
