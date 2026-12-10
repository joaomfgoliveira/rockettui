## MODIFIED Requirements

### Requirement: Which elements can be pressed
The client SHALL offer the `button` elements, and each option of an `overflow` menu, that carry an `actionId`, a block id and an app id, in the order the message draws them. A menu option is listed by its own text and its value is what is sent. A menu option that has a `url`, an element with a `confirm` dialog, an element that lacks any of the three ids, any other element type and a system message or a deleted line SHALL NOT be offered.

#### Scenario: Poll options
- **WHEN** a poll message has three option sections, each with a `vote` button
- **THEN** the picker lists the three options by their text, in order

#### Scenario: Finish entry
- **WHEN** the question section of an open poll has an overflow menu with one option, "Finish the poll"
- **THEN** the picker lists "Finish the poll" before the poll's options

#### Scenario: A finished poll
- **WHEN** the poll has no buttons and no menu any more
- **THEN** `app_action` says there is nothing to press and opens nothing

#### Scenario: A link option
- **WHEN** a menu option has a `url`
- **THEN** it is not offered

### Requirement: Choosing and sending
`app_action` (default `ga`, rebindable, Normal mode) on the message under the cursor SHALL open a picker of its pressable elements; moving, Enter and Esc work as in the other pickers. Enter on a button SHALL close the picker and send one interaction to the app that owns it. Enter on a menu option SHALL ask for confirmation first, and a second Enter on the same option SHALL send it. No choice SHALL send more than one request.

#### Scenario: Vote
- **WHEN** the user presses `ga`, moves to the second option and presses Enter
- **THEN** one `blockAction` interaction for that option's button is sent and the picker closes

#### Scenario: Finish needs a second Enter
- **WHEN** the user selects "Finish the poll" and presses Enter once
- **THEN** nothing is sent, the picker stays open and the status line asks for Enter again

#### Scenario: Confirmed
- **WHEN** the user presses Enter a second time on the same menu option
- **THEN** one `blockAction` with the option's value is sent and the picker closes

#### Scenario: Cancel
- **WHEN** the user presses Esc in the picker
- **THEN** nothing is sent

#### Scenario: Confirmation cancelled
- **WHEN** the user moves to another row, or the list changes, after the first Enter
- **THEN** nothing is sent and the next Enter on the option asks again

#### Scenario: No pressable element
- **WHEN** the message under the cursor has none
- **THEN** a short status text says so and no picker opens
