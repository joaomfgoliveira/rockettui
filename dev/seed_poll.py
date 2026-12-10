#!/usr/bin/env python3
"""Post two poll-shaped messages to the throwaway local server, to look at them in rockettui.

Usage: python3 -I dev/seed_poll.py [room-name]     (from the repository root; default: general)

The local Docker server has no Polls app, so this posts the `blocks` an open poll and a finished
poll would carry, shaped from the app source (sampaiodiego/rocket.chat.app-poll), through
chat.postMessage as the dev user. It answers one question for `show-polls` task 1.1: does this
server version keep `blocks` sent by a normal user? The answer is printed as yes/no and counts.

Standard library only. Same output rule as dev/probe_quote.py: a line holds only counts and
yes/no flags, never a credential or a message text, and a line with a secret value is refused. The
server must be on loopback; this script must never target the company server (CLAUDE.md Policy).
"""

import json
import os
import sys
import urllib.error
import urllib.parse
import urllib.request

PROJECT = os.environ.get("RT_PROJECT", "rockettui-dev")
REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP_ENV = os.path.join(REPO, "dev", "state", PROJECT, ".env.local")
SECRETS = set()


def out(line):
    for secret in SECRETS:
        if secret and secret in line:
            print("SEED FAIL: refusing to print a secret value")
            sys.exit(1)
    print(line)


def read_env(path):
    values = {}
    with open(path) as handle:
        for line in handle:
            line = line.strip()
            if line and not line.startswith("#") and "=" in line:
                key, _, value = line.partition("=")
                values[key] = value
    return values


def text(kind, value):
    return {"type": kind, "text": value}


def option(index, label, bar, voters, open_poll):
    blocks = [
        {
            "type": "section",
            "text": text("plain_text", label),
            **(
                {
                    "accessory": {
                        "type": "button",
                        "actionId": "vote",
                        "value": str(index),
                        "text": text("plain_text", "Vote"),
                    }
                }
                if open_poll
                else {}
            ),
        },
        {"type": "context", "elements": [text("mrkdwn", bar)]},
    ]
    if voters:
        blocks.append({"type": "context", "elements": [text("mrkdwn", voters)]})
    return blocks


def poll(question, open_poll):
    head = {"type": "section", "text": text("plain_text", question)}
    if open_poll:
        head["accessory"] = {
            "type": "overflow",
            "actionId": "finish",
            "options": [{"text": text("plain_text", "Finish the poll"), "value": "finish"}],
        }
    blocks = [head]
    if not open_poll:
        blocks.append({"type": "context", "elements": [text("mrkdwn", "Poll finished")]})
    blocks.append({"type": "divider"})
    blocks += option(0, "Pizza", "2 votes (66%)", "alice, bob", open_poll)
    blocks += option(1, "Sushi", "1 vote (33%)", "carol", open_poll)
    blocks += option(2, "Salad", "0 votes (0%)", "", open_poll)
    return blocks


def api(base, auth, method, path, body=None, query=None):
    url = base + path + ("?" + urllib.parse.urlencode(query) if query else "")
    headers = {"Content-Type": "application/json", "X-User-Id": auth[0], "X-Auth-Token": auth[1]}
    data = None if body is None else json.dumps(body).encode()
    request = urllib.request.Request(url, data=data, method=method, headers=headers)
    try:
        with urllib.request.urlopen(request, timeout=30) as response:
            return response.status, json.loads(response.read() or b"null")
    except urllib.error.HTTPError as error:
        return error.code, None
    except (urllib.error.URLError, OSError, ValueError):
        return 0, None


def main():
    room = sys.argv[1] if len(sys.argv) > 1 else "general"
    try:
        app = read_env(APP_ENV)
        base = app["ROCKETTUI_SERVER_URL"].rstrip("/")
        auth = (app["ROCKETTUI_USER_ID"], app["ROCKETTUI_TOKEN"])
    except (OSError, KeyError):
        print("SEED FAIL: no dev state files; run dev/seed.py up and seed first")
        return 1
    SECRETS.update(auth)
    if urllib.parse.urlparse(base).hostname not in ("127.0.0.1", "localhost"):
        print("SEED FAIL: not a loopback server")
        return 1
    for question, open_poll in (("Where do we eat on Friday?", True), ("Which day for the demo?", False)):
        blocks = poll(question, open_poll)
        status, reply = api(
            base,
            auth,
            "POST",
            "/api/v1/chat.postMessage",
            {"channel": "#" + room, "text": question, "blocks": blocks},
        )
        message = (reply or {}).get("message") or {}
        mid = message.get("_id")
        kept_on_post = len(message.get("blocks") or [])
        kept = 0
        if mid:
            _, got = api(base, auth, "GET", "/api/v1/chat.getMessage", query={"msgId": mid})
            kept = len(((got or {}).get("message") or {}).get("blocks") or [])
        out(
            "open=%s post_status=%d sent_blocks=%d blocks_in_answer=%d blocks_when_read_back=%d kept=%s"
            % (
                "yes" if open_poll else "no",
                status,
                len(blocks),
                kept_on_post,
                kept,
                "yes" if kept == len(blocks) else "no",
            )
        )
    return 0


if __name__ == "__main__":
    sys.exit(main())
