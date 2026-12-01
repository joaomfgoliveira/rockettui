# Spec Delta

## ADDED Requirements

### Requirement: Block markdown reference
The Markdown section of the help overlay SHALL also list the block formats: an unordered, an ordered and a task list item, a quote, a heading, a rule and a fenced block, each as typed beside how it is drawn in the real style, by the same layout as a message. The examples SHALL follow the active theme and the marker strings.

#### Scenario: Block examples shown
- **WHEN** the user runs `:markdown`
- **THEN** the section lists `- item`, `1. item`, `- [x] done`, `> quote`, `# Heading`, `---` and a fenced block, each drawn as a message draws it

#### Scenario: Themed
- **WHEN** `theme.toml` sets `bullet = "*"`
- **THEN** the list example in the section starts with `*`
