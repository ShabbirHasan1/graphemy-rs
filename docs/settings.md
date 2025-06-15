# Settings

## General Tab

The general tab contains the following settings:

- **Character Size**: The size of the base character box drawn in the character editor grid.
- **Grid Size**: The size of the grid drawn in the character editor. Also used as the base for computing the grid snap increment.
- **Writing Direction**: Used to determine the default next character position for new characters. Note that changing writing this setting does not affect new characters.

## Stroke Tab

This tab is used to set up path stroke settings.

Each setting must have a unique name to function properly. Clashing names within the same category may result in data loss when saving.
Name collisions in different categories will result in the stroke setting in the higher category being used.

### Basic Uniform Strokes

These stroke settings use the standard SVG settings for line cap, line join, and line width. When used with SVG output, they generate very minimal overhead in the file.

### Pens

A pen stroke emulates a polygon being traced along the path by creating a new filled path in the SVG output. Pen strokes allow selection and configuration of the used polygon.

Currently, only rectangles are available, which may be configured by width, height, and angle.

## Typesetting Tab

This tab allows configuring the behavior of the typesetter.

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

### Space Width

This setting allows configuring the width of spaces between words. Only the default value is used in non-justified alignments. Minimum and maximum values represent how much the typesetter is allowed to adjust the spacing when justifying. It is recommended to set the maximum space width at a relatively high value if the script is intended to support justification.

### Default Typeset Settings

These settings configure the default line size and alignment, i.e. the values when opening a new typesetter window or running the **graphemy** CLI without specifying any settings.

## Editor Tab

- **Grid Size**: The size of the grid drawn in the character editor. Also used as the base for computing the grid snap increment.
- **Show Default Grid**: Whether to show the default uniform grid

### Guides

The guides section allows setting up custom guides to render on top of or instead of the default uniform grid in the character editor. Each guide consists of an origin point (typically this will be on either the x- or y-axis) and an angle. Note that these guides do not influence editor snapping.