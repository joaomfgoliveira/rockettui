#!/usr/bin/env python3
"""Live probe of room info for rockettui: what do rooms.info and rooms.get return for a topic,
a description and an announcement?

Usage: python3 -I dev/probe_room_info.py        (from the repository root)

Standard library only. Runs against the throwaway local server that dev/seed.py started
(RT_PROJECT, default rockettui-dev; rockettui-dev9 for the 9.0.0 stack). It asks:

  R1  Admin sets a topic, a description and an announcement on a throwaway room. Does each call
      answer 200?
  R2  GET rooms.info?roomId= as the dev user (no admin rights): status, the response's key names,
      and for each of topic / description / announcement whether it is present and a string.
  R3  GET rooms.get as the dev user: the same flags for the probe room's record.
  R4  The topic is cleared with an empty string: does rooms.info keep the key as "" or drop it?
  R5  A direct message of the dev user, if there is one: rooms.info key names and the same flags.
  R6  rooms.info for a room id that does not exist: status only.

Output rule: every line goes through out(). A line holds only a probe id, an endpoint, a status
code, key names, counts and yes/no flags. It never holds a credential, a topic, a description, an
announcement, a response body, a header or the server's error text. out() refuses any line that
contains a secret value. The server must be on loopback: this script creates and deletes a room as
admin and must never touch the company server (CLAUDE.md Policy).

The last line is `PROBE OK` only when every probe got an answer and the room this run created was
deleted. It touches only its own rt-probe-info* room.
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
BASE = ""
FIELDS = ("topic", "description", "announcement")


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


def keys(parsed):
    if isinstance(parsed, dict):
        return ",".join(sorted(parsed.keys())) or "none"
    return "none"


def yn(flag):
    return "yes" if flag else "no"


def flags(room):
    """Per field: absent, empty, or text (a non-empty string). Never the value itself."""
    if not isinstance(room, dict):
        return "room=absent"
    parts = []
    for field in FIELDS:
        if field not in room:
            state = "absent"
        elif not isinstance(room[field], str):
            state = "not-a-string"
        elif room[field] == "":
            state = "empty"
        else:
            state = "text"
        parts.append("%s=%s" % (field, state))
    return " ".join(parts)


def room_info(auth, rid):
    status, parsed = api("GET", "/api/v1/rooms.info", auth=auth, query={"roomId": rid})
    room = parsed.get("room") if isinstance(parsed, dict) else None
    return status, parsed, room if isinstance(room, dict) else None


def set_field(auth, rid, endpoint, key, value):
    status, _ = api("POST", "/api/v1/channels." + endpoint, {"roomId": rid, key: value}, auth)
    time.sleep(0.3)
    return status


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

        name = "rt-probe-info%s" % secrets.token_hex(3)
        status, reply = api(
            "POST", "/api/v1/channels.create", {"name": name, "members": [username]}, admin_auth
        )
        time.sleep(0.3)
        room = ((reply or {}).get("channel") or {}).get("_id")
        if status != 200 or not room:
            fail("setup could not create the probe room")
        created.append(room)
        out("setup rooms=1")

        # R1: set the three fields. The texts carry Markdown and a non-ASCII character so the
        # later probes can tell the server does not rewrite them; they are never printed.
        for label, endpoint, key, value in (
            ("topic", "setTopic", "topic", "probe topic **bold** café"),
            ("description", "setDescription", "description", "probe description"),
            ("announcement", "setAnnouncement", "announcement", "probe announcement https://x.test"),
        ):
            status = set_field(admin_auth, room, endpoint, key, value)
            expected += 1
            if status == 200:
                answered += 1
            out("R1 POST channels.%s status=%d" % (endpoint, status))

        # R2: rooms.info as the dev user.
        status, parsed, info = room_info(dev, room)
        expected += 1
        if status == 200 and info is not None:
            answered += 1
        out(
            "R2 GET rooms.info status=%d response_keys=%s room_keys=%s %s"
            % (status, keys(parsed), keys(info), flags(info))
        )
        if info is not None:
            out(
                "R2b topic_len_matches=%s html_keys_present=%s"
                % (
                    yn(info.get("topic") == "probe topic **bold** café"),
                    yn(any(k.endswith("Html") for k in info)),
                )
            )

        # R3: rooms.get as the dev user.
        status, parsed = api("GET", "/api/v1/rooms.get", auth=dev)
        update = parsed.get("update") if isinstance(parsed, dict) else None
        record = None
        if isinstance(update, list):
            record = next((r for r in update if isinstance(r, dict) and r.get("_id") == room), None)
        expected += 1
        if status == 200 and record is not None:
            answered += 1
        out(
            "R3 GET rooms.get status=%d rooms=%d room_keys=%s %s"
            % (
                status,
                len(update) if isinstance(update, list) else 0,
                keys(record),
                flags(record),
            )
        )

        # R4: clear the topic with an empty string.
        status = set_field(admin_auth, room, "setTopic", "topic", "")
        out("R4a POST channels.setTopic (empty) status=%d" % status)
        status, parsed, info = room_info(dev, room)
        expected += 1
        if status == 200 and info is not None:
            answered += 1
        out("R4b GET rooms.info status=%d %s" % (status, flags(info)))

        # R5: a direct message of the dev user, if any.
        status, parsed = api("GET", "/api/v1/subscriptions.get", auth=dev)
        subs = parsed.get("update") if isinstance(parsed, dict) else None
        dm = None
        if isinstance(subs, list):
            dm = next(
                (s.get("rid") for s in subs if isinstance(s, dict) and s.get("t") == "d"), None
            )
        if dm:
            status, parsed, info = room_info(dev, dm)
            expected += 1
            if status == 200 and info is not None:
                answered += 1
            out("R5 GET rooms.info (dm) status=%d room_keys=%s %s" % (status, keys(info), flags(info)))
        else:
            out("R5 skipped: the dev user has no direct message")

        # R6: a room id that does not exist.
        status, _, _ = room_info(dev, "rt" + secrets.token_hex(8))
        expected += 1
        if status != 0:
            answered += 1
        out("R6 GET rooms.info (unknown room) status=%d" % status)
    finally:
        deleted = 0
        total = len(created)
        if admin_auth is not None:
            for rid in created:
                st, _ = api("POST", "/api/v1/channels.delete", {"roomId": rid}, admin_auth)
                time.sleep(0.1)
                if st == 200:
                    deleted += 1
        out("cleanup deleted=%d/%d" % (deleted, total))
        cleaned = deleted == total

    if expected == 0 or answered != expected:
        out("PROBE FAIL: %d of %d probes answered" % (answered, expected))
        return 1
    if not cleaned:
        out("PROBE FAIL: the probe room was not deleted")
        return 1
    out("PROBE OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
