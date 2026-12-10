## MODIFIED Requirements

### Requirement: Interactive elements are shown, not usable
A section accessory or context element that is a `button` or an `overflow` menu SHALL be drawn as a dim label with the element's text. Drawing SHALL NOT take a key or send anything; a button can be pressed only through `app_action` (`message-app-actions`). An overflow menu SHALL NOT be pressable. Pressing a key that would otherwise act on the message SHALL behave as before.

#### Scenario: Vote button
- **WHEN** an option section has a `vote` button
- **THEN** the option row shows the button label dimmed, and only `app_action` can send it

#### Scenario: Overflow menu
- **WHEN** a section has an overflow menu
- **THEN** its mark is drawn and no key presses it
