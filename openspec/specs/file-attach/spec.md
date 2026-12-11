# file-attach Specification

## Purpose

Lets the user attach files from disk to a draft from the keyboard, by browsing in a file picker, shown as chips so they can be sent with the message.

## Requirements

### Requirement: Path checks
Every attach SHALL accept only a regular file that the user can read, whose size is at most the attachment size cap (20 MiB). Directories, devices, sockets and FIFOs SHALL be refused, and a symlink SHALL be followed and the target checked. An empty file SHALL be refused. A refusal SHALL name its reason in a fixed status-bar message (not a file, unreadable, too large) and SHALL NOT include the path.

#### Scenario: Not a regular file
- **WHEN** the user presses `Space` or `Enter` on an entry that is a FIFO or a device
- **THEN** the status bar says it is not a file and no chip is added

#### Scenario: Too large
- **WHEN** the file is larger than the cap
- **THEN** the status bar says it is too large and no chip is added

#### Scenario: Symlink
- **WHEN** the entry is a symlink to a readable regular file
- **THEN** the chip is added for the target, named as the link

### Requirement: File name
The name of a chip, of its pending row and of the upload SHALL be the last component of the path with control characters and path separators removed. A name that is empty after that SHALL be replaced by `file`. Names are untrusted text and SHALL be sanitized for the terminal wherever they are shown.

#### Scenario: Control characters
- **WHEN** the file name contains an escape sequence
- **THEN** the chip shows the name with the control characters removed

### Requirement: The file picker
The `attach_file` action, bound by default to `<C-o>` in Insert mode and the only way to attach a file, SHALL open the file picker as an overlay that takes every key. It SHALL list the entries of one directory, directories first and then files, each sorted by name ignoring case, with files showing their size. Hidden entries SHALL be left out until toggled. Opening it SHALL NOT change the mode, the draft or the open room. The key SHALL be rebindable.

#### Scenario: Open
- **WHEN** the user presses `<C-o>` in Insert mode
- **THEN** the picker shows the entries of its start directory and the draft is unchanged

#### Scenario: Unreadable directory
- **WHEN** the directory cannot be read
- **THEN** the picker shows an empty list and a fixed error line, and the user can still go to the parent

### Requirement: Picker navigation
In the picker, `j`/`Down` and `k`/`Up` SHALL move the selection, stopping at the ends. `l`, `Right` and `Enter` on a directory SHALL enter it, and `h`, `Left` and `Backspace` SHALL go to its parent. `.` SHALL toggle hidden entries. `Esc` outside the filter line and `Ctrl-c` anywhere SHALL close the picker and change nothing else; `Ctrl-c` SHALL NOT quit.

#### Scenario: Enter and leave a directory
- **WHEN** the user presses `l` on `Documents/` and then `h`
- **THEN** the picker shows `Documents/` and then its parent again

#### Scenario: Cancel
- **WHEN** the user presses `Esc`
- **THEN** the picker closes and the draft is as it was

### Requirement: Picker filter
`/` SHALL open the filter line, where every printable key, `j`, `k`, `h`, `l` and `.` included, is added to the filter text and `Backspace` deletes a character. While it is open the list SHALL keep only the entries whose name contains the filter as a subsequence, ignoring case, with the first selected, and the arrows and `Ctrl-j`/`Ctrl-k` SHALL still move the selection.

#### Scenario: Filter
- **WHEN** the user presses `/` and types `rpt`
- **THEN** only the entries whose name contains r, p and t in order are listed, and the first is selected

#### Scenario: Navigation letters are text
- **WHEN** the filter line is open and the user types `hello.log`
- **THEN** the filter is `hello.log` and the selection and directory do not move

### Requirement: Leaving the filter line
`Enter` on the filter line SHALL close it and keep the filter; `Esc` SHALL close it and clear the filter; `Ctrl-u` SHALL clear the text. Entering or leaving a directory SHALL clear the filter.

#### Scenario: Keep the filter
- **WHEN** the user presses `Enter` on the filter line
- **THEN** the line closes, the filtered list stays, and `j` and `k` move the selection again

#### Scenario: Clear on entering a directory
- **WHEN** a filter is set and the user enters a directory
- **THEN** the filter is empty and all entries of that directory are listed

### Requirement: Choosing files in the picker
`Enter` on a file SHALL add a chip for it, and close the picker. `Space` on a file SHALL mark or unmark it and move the selection down; with files marked, `Enter` SHALL add one chip for each marked file, in the order marked, and close the picker. A file the path checks refuse SHALL NOT be marked or added and SHALL show the fixed refusal on the status bar. Marks SHALL belong to the open picker and be lost when it closes.

#### Scenario: One file
- **WHEN** the user presses `Enter` on `report.pdf`
- **THEN** the picker closes and the draft holds a chip for it

#### Scenario: Several files
- **WHEN** the user marks `a.txt` and `b.txt` with `Space` and presses `Enter`
- **THEN** the draft holds a chip for `a.txt` and then one for `b.txt`

#### Scenario: Refused file
- **WHEN** the user presses `Space` on a file over the size cap
- **THEN** it is not marked and the status bar says it is too large

### Requirement: Choose files in the system's file chooser
`o` while navigating SHALL show the system's own file chooser (`zenity` or `kdialog`, whichever is installed, started without a shell), opened on the directory being listed, where several files can be picked. The files picked SHALL be checked and added as chips, in the order given, and the picker SHALL close; cancelling the chooser SHALL leave the picker as it was. While the chooser is on screen another SHALL NOT be started. On the filter line `o` SHALL be text.

#### Scenario: Pick in the chooser
- **WHEN** the picker lists `~/Documents` and the user presses `o` and picks `a.pdf` and `b.pdf` in the chooser
- **THEN** the draft holds a chip for each and the picker is closed

#### Scenario: Cancel the chooser
- **WHEN** the user presses `o` and cancels the chooser
- **THEN** the picker is open and unchanged and the draft has no new chip

#### Scenario: Refused pick
- **WHEN** a path the chooser returned fails the path checks
- **THEN** it is not added and the status bar gives the fixed refusal

### Requirement: Chooser unavailable
When no chooser program is installed, `o` SHALL show a fixed status-bar error naming `zenity` and `kdialog`, and a chooser that fails SHALL show a fixed error; the picker SHALL stay open in both cases. No path SHALL appear in a status message, a log or a `Debug` string, nor SHALL one reach any program but the chooser.

#### Scenario: Nothing installed
- **WHEN** neither `zenity` nor `kdialog` is installed and the user presses `o`
- **THEN** the status bar says no file chooser was found and to install one of them

### Requirement: Picker start directory
The picker SHALL start in the directory it was last left from in this session, or in the directory the app was started in when it has not been used. The directory SHALL be kept in memory only. If it no longer exists the picker SHALL start in the home directory.

#### Scenario: Reopen
- **WHEN** the user attached a file from `~/Downloads` and opens the picker again
- **THEN** it lists `~/Downloads`

### Requirement: File chips
A file chip SHALL show the sanitized name and the size, and SHALL be one unit of the draft like an image chip: cursor motions step over it whole and one delete next to it removes it whole. Typing SHALL NOT be able to produce or split a chip. A chip SHALL hold the path and not the contents. Chips SHALL live in memory with the draft: switching room or thread keeps and restores them, and clearing the draft drops them.

#### Scenario: Delete a chip
- **WHEN** the cursor is just after a file chip and the user presses backspace
- **THEN** the chip is gone from the draft

#### Scenario: Switch room
- **WHEN** the draft holds a file chip and the user opens another room and comes back
- **THEN** the draft still holds the chip

### Requirement: Privacy of paths and contents
No path and no file content SHALL be logged or printed, and the `Debug` of every type that holds a path or the bytes SHALL print lengths only. rockettui SHALL NOT copy, cache or write an attached file to disk.

#### Scenario: Debug output
- **WHEN** a type that holds an attached file's path is formatted with `Debug`
- **THEN** the output holds no part of the path or the contents
