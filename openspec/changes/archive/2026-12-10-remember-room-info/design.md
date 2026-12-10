# Design

## Context

See proposal.md. `App::room_info_shown` is a flag, off at start. The emoji box already keeps a small file in `$XDG_STATE_HOME/rockettui` (`LoadRecents`, `SaveRecents`, `load_recents`, `save_recents`): read once at start on a blocking thread, written to a temporary file with mode 0600 and renamed, failures silent, and these two effects run even when the server client could not be built.

## Goals / Non-Goals

**Goals:**
- The banner comes back as it was left, with no setting to configure.

**Non-Goals:**
- Per-room memory, a `config.toml` switch, remembering other UI state.

## Decisions

- **A separate file `room-info`** in the state directory holding `on` or `off`, rather than adding a line to the emoji file: the emoji file is parsed by `emoji_recents` and a flag there would couple two unrelated features. Alternative: one general `ui-state` file; rejected for one flag, and easy to introduce later.
- **Same I/O pattern as the emoji file:** `Effect::LoadRoomInfoFlag` answers `Action::RoomInfoFlagLoaded(bool)`; `Effect::SaveRoomInfoFlag(bool)` answers nothing. Both need no server, are read capped (a few bytes), regular files only, written 0600 through a temporary file and a rename.
- **Saved on every toggle,** not at quit, so a crash or a killed terminal keeps the last choice.
- **Late answer loses to the user:** a `room_info_touched` flag is set by `gi`; the loaded value is applied only if it was never set. When it is applied and on, the open room's info is requested so the banner is fresh (`on_open` already does this for rooms opened after).
- **Only `on` is trusted:** the file means on only when its trimmed text is exactly `on`; anything else is off.

## Risks / Trade-offs

- [A banner that is on in a room with no info shows the "This room has no info" notice at every start] → The existing rule applies only on toggling; at start nothing is said, the banner just draws nothing.
- [The first room opens before the file is read, so its banner appears a moment later] → Acceptable: the load is a few bytes; the info request is sent when the answer arrives.
- [No state directory (no `HOME`)] → The load answers off and the save is skipped, as for the emoji file.
