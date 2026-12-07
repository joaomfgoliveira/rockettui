#!/usr/bin/env python3
"""Live probe of user presence for rockettui (dm-presence): which REST endpoint gives the status of
a user, which realtime stream announces a change, and what its events look like.

Usage: python3 -I dev/probe_presence.py        (from the repository root)
       RT_PROJECT=rockettui-dev9 python3 -I dev/probe_presence.py   (the 9.0.0 stack)

Standard library only. Reuses the websocket client of dev/probe_ddp.py. Runs against the throwaway
local server that dev/seed.py started and nothing else: it reads credentials only from
dev/state/<RT_PROJECT>/ in-process and exits unless the server is on loopback.

It asks:
  P0  GET /api/info: the server version.
  R1  REST candidates as the dev user, for the seeded user alice: users.presence (no params and
      with ids), users.getStatus, users.info. Status code, response key names, and the status
      value of alice if the response has one.
  D1  DDP login with the PAT, then which presence subscriptions the server accepts
      (ready / nosub): stream-user-presence and stream-notify-logged user-status.
  D2  alice sets her status to away, busy, offline, then online through REST. For each step, which
      events reached the dev user's socket: collection, event-name kind, and the shape of the
      arguments (numbers, status words, and placeholders for alice's id and name).
  D3  alice is set back to online.

Output rule: every line goes through out(). A line holds only a probe id, an endpoint, a status
code, key names, counts, the four status words, small integers and yes/no flags. Never a
credential, a user id (alice's id is printed as <alice-id>), a message or a response body. out()
refuses any line that contains a secret value.

The last line is `PROBE OK` only when every probe got an answer and alice is online again.
"""

import importlib.util
import os
import sys
import urllib.parse

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location("probe_ddp", os.path.join(HERE, "probe_ddp.py"))
ddp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ddp)

out = ddp.out
fail = ddp.fail
STATUS_WORDS = ("online", "away", "busy", "offline")
ALICE = {"id": None}


def desc(value, depth=0):
    """A value's shape, never its content (ids and names become placeholders)."""
    if isinstance(value, bool):
        return "bool"
    if isinstance(value, int):
        return "int:%d" % value if 0 <= value <= 9 else "int"
    if isinstance(value, str):
        if value in STATUS_WORDS:
            return value
        if value == "":
            return "empty-str"
        if ALICE["id"] and value == ALICE["id"]:
            return "<alice-id>"
        if value == "alice":
            return "<alice-name>"
        return "str"
    if value is None:
        return "null"
    if isinstance(value, dict):
        return "obj[%s]" % ",".join(sorted(value.keys())) if depth < 2 else "obj"
    if isinstance(value, list):
        if depth >= 2:
            return "list(%d)" % len(value)
        return "list(%d)[%s]" % (len(value), ",".join(desc(v, depth + 1) for v in value[:6]))
    return type(value).__name__


def status_of(user):
    """The status word of one user record, or 'absent' / 'other'."""
    if not isinstance(user, dict) or "status" not in user:
        return "absent"
    return user["status"] if user["status"] in STATUS_WORDS else "other"


def rest_probe(label, path, query, auth):
    suffix = "?" + urllib.parse.urlencode(query) if query else ""
    status, body = ddp.api("GET", path + suffix, auth=auth)
    parts = ["%s: GET %s%s status=%d keys=[%s]" % (label, path, "?" + ",".join(sorted(query)) if query else "", status, ddp.shape(body) if body else "none")]
    if isinstance(body, dict):
        users = body.get("users")
        if isinstance(users, list):
            alice = [u for u in users if isinstance(u, dict) and u.get("username") == "alice"]
            parts.append("users=%d item_keys=[%s] alice=%s" % (
                len(users), ddp.shape(users[0]) if users and isinstance(users[0], dict) else "none",
                status_of(alice[0]) if alice else "not-listed"))
        elif isinstance(body.get("user"), dict):
            parts.append("user_keys_have_status=%s alice=%s" % (
                "yes" if "status" in body["user"] else "no", status_of(body["user"])))
        else:
            parts.append("status_field=%s" % desc(body.get("status")))
        if "full" in body:
            parts.append("full=%s" % desc(body.get("full")))
    out(" ".join(parts))
    return status == 200


def describe_events(msgs):
    """One line per `changed` message: collection, whether eventName is alice's id, the args."""
    lines = []
    for msg in msgs:
        if msg.get("msg") != "changed":
            continue
        fields = msg.get("fields") or {}
        name = fields.get("eventName")
        kind = desc(name) if isinstance(name, str) and (name == ALICE["id"] or name in STATUS_WORDS) else (
            "str:" + name if isinstance(name, str) and len(name) < 24 and name.replace("-", "").replace("/", "").isalpha() else desc(name))
        lines.append("%s event=%s args=%s" % (
            msg.get("collection"), kind, desc(fields.get("args") or [])))
    return lines


def main():
    if not os.path.isdir(ddp.STATE_DIR):
        fail("no local stack; run `python3 -I dev/seed.py up` and `seed` first")
    app = ddp.read_env(ddp.APP_ENV)
    admin = ddp.read_env(ddp.ADMIN_ENV)
    ddp.BASE = app["ROCKETTUI_SERVER_URL"].rstrip("/")
    parsed = urllib.parse.urlparse(ddp.BASE)
    if parsed.hostname not in ddp.LOOPBACK:
        fail("server is not loopback; this probe never talks to anything else")
    dev = (app["ROCKETTUI_USER_ID"], app["ROCKETTUI_TOKEN"])
    ddp.SECRETS.update(dev)
    ddp.SECRETS.update(v for k, v in admin.items() if k.endswith("PASS"))
    alice = ddp.rest_login("alice", admin["ALICE_PASS"])
    ALICE["id"] = alice[0]
    answered = expected = 0

    status, info = ddp.api("GET", "/api/info")
    version = (info or {}).get("version")
    out("P0: GET /api/info status=%d version=%s" % (status, version if isinstance(version, str) and len(version) < 20 else "unknown"))

    # R1: REST candidates, as the dev user, asking about alice.
    for label, path, query in (
        ("R1a", "/api/v1/users.presence", None),
        ("R1b", "/api/v1/users.presence", {"ids": alice[0]}),
        ("R1c", "/api/v1/users.getStatus", {"userId": alice[0]}),
        ("R1d", "/api/v1/users.info", {"userId": alice[0]}),
    ):
        expected += 1
        if rest_probe(label, path, query, dev):
            answered += 1

    # D1: DDP login and the presence subscriptions.
    ws = ddp.WebSocket(parsed.hostname, parsed.port or 80, "/websocket")
    ws.recv_json(5)
    ws.send_json({"msg": "connect", "version": "1", "support": ["1", "pre2", "pre1"]})
    reply = ws.recv_json(5)
    if (reply or {}).get("msg") != "connected":
        fail("DDP connect did not answer `connected`")
    result, error, _ = ddp.ddp_call(ws, "login", [{"resume": dev[1]}], "1")
    if result is None or error is not None:
        fail("DDP login with the PAT did not succeed")
    out("D1a: login ok=yes")
    subscribed = []
    for label, sub_id, name, params in (
        ("D1b", "s-presence", "stream-user-presence", ["", {"added": [alice[0]], "removed": []}]),
        ("D1c", "s-logged", "stream-notify-logged", ["user-status", False]),
        ("D1d", "s-presence-user", "user-presence", [""]),
    ):
        expected += 1
        state, seen = ddp.sub(ws, name, params, sub_id)
        if state in ("ready", "nosub"):
            answered += 1
        if state == "ready":
            subscribed.append(name)
        out("%s: sub %s -> %s early_events=%d" % (label, name, state, len(ddp.events_of(seen))))
        for line in describe_events(seen):
            out("%s:   early %s" % (label, line))

    # D2: alice changes her status; what reaches the dev socket?
    ws.drain(1)
    for step, word in (("a", "away"), ("b", "busy"), ("c", "offline"), ("d", "online")):
        expected += 1
        status, _ = ddp.api("POST", "/api/v1/users.setStatus", {"status": word, "message": ""}, auth=alice)
        out("D2%s: alice setStatus %s -> status=%d" % (step, word, status))
        if status == 200:
            answered += 1
        msgs = ws.drain(3)
        events = describe_events(msgs)
        out("D2%s: events_received=%d" % (step, len(events)))
        for line in events:
            out("D2%s:   %s" % (step, line))

    # D3: alice is online again (the last step above); confirm through REST.
    expected += 1
    status, body = ddp.api("GET", "/api/v1/users.getStatus?userId=" + alice[0], auth=dev)
    final = (body or {}).get("status") if isinstance(body, dict) else None
    out("D3: alice final status via REST=%s" % (final if final in STATUS_WORDS else "unknown"))
    if final == "online":
        answered += 1
    out("subscriptions accepted: [%s]" % ",".join(subscribed) if subscribed else "subscriptions accepted: none")
    if answered == expected:
        out("PROBE OK")
        return 0
    out("PROBE INCOMPLETE: %d of %d probes answered" % (answered, expected))
    return 1


if __name__ == "__main__":
    sys.exit(main())
