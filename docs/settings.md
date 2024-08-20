# Settings

## General Tab

The general tab contains the following settings:

- **Character Size**: The size of the base character box drawn in the character editor grid.
- **Grid Size**: The size of the grid drawn in the character editor. Also used as the base for computing the grid snap increment.
- **Writing Direction**: Used to determine the default next character position for new characters. Note that changing writing this setting does not affect new characters.

## Stroke Tab

This tab is used to set up path stroke settings. Each stroke setting is named and contains line cap, line join, and line width settings. Stroke setting names must be unique.

## Line Break Tab

This tab allows configuring the behavior of the typesetter surrounding line breaks. There are two settings:

### Line Break Trigger

This setting selects when line breaks may be triggered. The following options are available:

- **Disabled**: Never triggers a line break, even for explicit newlines in the source text
- **Manual**: Only breaks on explicit newlines
- **Automatic**: Breaks on newlines and may automatically break spaces if the configured line size would be exceeded otherwise
- **On Characters**: Allows specifying after which characters an automatic line break may be inserted

The **Manual** and **Automatic** mode rely on the parser fallbacks for newlines and spaces. If the project's parsing settings override the behavior parsing these characters, line breaks may not trigger as expected.

### Line Break Offset

This setting determines where lines are placed. The following options are available:

- **Static**: Offsets the start of each line by a static amount from the start of the previous line, specified as *x* and *y* offsets.
- **Dynamic**: Determines the position of each line using the bounding boxes of lines in the given direction, adding the specified margin between lines.