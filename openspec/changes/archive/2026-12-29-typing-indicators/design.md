## Context

Protocol, read from Rocket.Chat 8.9.1 (`client/lib/UserAction.ts`, `packages/streamer/src/notifications.module.ts`); 9.0.0 not checked:

- Stream `notify-room`, event `<rid>/user-activity`, args `[name, ["user-typing"], {tmid?}]`; an empty list means stopped. On the wire: `sub` to `stream-notify-room`, and a `stream-notify-room` method call to send.
- The server accepts a write only when `name` is the user's `name` or `username`, chosen by `UI_Use_Real_Name`.
- The web client renews every 5 s and gives up after 15 s, both ways.

Today the realtime task only logs in and subscribes; `RtHandle` carries subscriptions to it. The reducer has no clock of its own.

## Goals / Non-Goals

**Goals:** see the spec.

**Non-Goals:** recording, uploading and playing activities; a sidebar marker for rooms not open; presence changes.

## Decisions

1. **Subscribe for the open room only**, as the web client does. The room is published to the task like the wanted delete rooms (a watch value), so it is resubscribed after a reconnect. Alternative: every joined room, which doubles the subscriptions for nothing shown.
2. **State in `App`:** typers keyed by (room, optional thread, name) with an expiry, and the user's own notice (target, last sent). Times come from the reducer's clock action; the event loop arms a wake-up only while either is non-empty. Alternative: a task per typer, which breaks the one-reducer shape.
3. **Sending goes over the websocket**, through a new outbound channel on `RtHandle`, drained by the event loop. Not `effect::spawn`, which only has the REST client. No queue: if there is no live connection the notice is discarded.
4. **Own typing is derived in one place** after each action, from mode, input target and whether the text changed, so every way of stopping is covered without a call at each site.
5. **The server's name setting is read once after `GET me`**, with `GET settings.public`, which needs no login. 8.9.1 was already measured to ignore an `_id` filter there, so it is paged through like the `Site_Url` lookup, sharing that code.
6. **Display on the bottom border** of the pane: no row moves and no clash with the reply and quote titles of the input bar.

## Risks / Trade-offs

- [9.0.0 may differ] -> check against the local 9.0.0 server.
- [A lost stop leaves someone shown] -> the 15 s expiry.
- [Names are personal data] -> redacted in `Debug`, never logged.
- [Redraws from expiry] -> wake-up only while something is pending.
