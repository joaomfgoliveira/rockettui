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
  D4  alice connects over DDP (her presence is then real, not computed offline for want of a
      connection), and the REST list is asked with several ids at once (R2a-R2c).
  D5  with alice connected she sets away, busy, offline, then online. For each step: the events
      on the dev socket (with the numeric status code) and the status word REST gives, so each
      code is paired with its word.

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
BOB = {"id": None}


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
        if BOB["id"] and value == BOB["id"]:
            return "<bob-id>"
        if value == "alice":
            return "<alice-name>"
        if value == "bob":
            return "<bob-name>"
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
            full = body.get("full")
            parts.append("full=%s" % (("true" if full else "false") if isinstance(full, bool) else desc(full)))
        if isinstance(body.get("users"), list):
            counts = {}
            for user in body["users"]:
                word = status_of(user)
                counts[word] = counts.get(word, 0) + 1
            parts.append("statuses=[%s]" % ",".join("%s:%d" % (k, counts[k]) for k in sorted(counts)))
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
    # D4: alice connects over DDP with her own token.
    status, bob_info = ddp.api("GET", "/api/v1/users.info?username=bob", auth=dev)
    bob_id = ((bob_info or {}).get("user") or {}).get("_id")
    BOB["id"] = bob_id
    aws = ddp.WebSocket(parsed.hostname, parsed.port or 80, "/websocket")
    aws.recv_json(5)
    aws.send_json({"msg": "connect", "version": "1", "support": ["1", "pre2", "pre1"]})
    areply = aws.recv_json(5)
    expected += 1
    if (areply or {}).get("msg") != "connected":
        out("D4a: alice DDP connect failed")
    else:
        result, error, _ = ddp.ddp_call(aws, "login", [{"resume": alice[1]}], "a1")
        ok = result is not None and error is None
        out("D4a: alice DDP login ok=%s" % ("yes" if ok else "no"))
        if ok:
            answered += 1
        msgs = ws.drain(3)
        events = describe_events(msgs)
        out("D4b: events_received_when_alice_connects=%d" % len(events))
        for line in events:
            out("D4b:   %s" % line)
        # Several ids at once: alice (connected) and bob (not): which format does the server read?
        for label, ids in (
            ("R2a", alice[0]),
            ("R2b", "%s,%s" % (alice[0], bob_id)),
            ("R2c", "%s,%s" % (bob_id, alice[0])),
        ):
            expected += 1
            if rest_probe(label, "/api/v1/users.presence", {"ids": ids}, dev):
                answered += 1
        # D5: the statuses, with alice connected.
        for step, word in (("a", "away"), ("b", "busy"), ("c", "offline"), ("d", "online")):
            expected += 1
            status, _ = ddp.api("POST", "/api/v1/users.setStatus", {"status": word, "message": ""}, auth=alice)
            msgs = ws.drain(3)
            _, body = ddp.api("GET", "/api/v1/users.getStatus?userId=" + alice[0], auth=dev)
            got = (body or {}).get("status") if isinstance(body, dict) else None
            out("D5%s: alice setStatus %s -> status=%d rest_status=%s" % (step, word, status, got if got in STATUS_WORDS else "unknown"))
            if status == 200:
                answered += 1
            for line in describe_events(msgs):
                out("D5%s:   %s" % (step, line))
        aws.sock.close()
    out("subscriptions accepted: [%s]" % ",".join(subscribed) if subscribed else "subscriptions accepted: none")
    if answered == expected:
        out("PROBE OK")
        return 0
    out("PROBE INCOMPLETE: %d of %d probes answered" % (answered, expected))
    return 1


if __name__ == "__main__":
    sys.exit(main())
