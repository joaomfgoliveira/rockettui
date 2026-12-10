## MODIFIED Requirements

### Requirement: Interactive elements are shown, not usable
A section accessory or context element that is a `button` or an `overflow` menu SHALL be drawn as a dim label with the element's text, and a menu as a fixed mark. Drawing SHALL NOT take a key or send anything; a button, or an option of a menu, can be pressed only through `app_action` (`message-app-actions`). Pressing a key that would otherwise act on the message SHALL behave as before.

#### Scenario: Vote button
- **WHEN** an option section has a `vote` button
- **THEN** the option row shows the button label dimmed, and only `app_action` can send it

#### Scenario: Overflow menu
- **WHEN** a section has an overflow menu
- **THEN** its mark is drawn and only `app_action` can choose one of its options
