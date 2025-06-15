# Character Charts

**Graphemy** currently has basic support for automatically creating character charts. These charts show the typeset characters alongside a romanization or other label.

## Chart Editor

The chart editor, opened using the *Charts* button on the menu bar, shows a chart selector and options in the top bar above either an editor for the chart or a rendered preview.

### Chart Selection

Clicking the top left button opens a menu with all defined charts. At the bottom of the list is an option to add a new chart with a grid of buttons to specify the size.

### Chart Options

Clicking the gear icon brings up a settings panel.

- **Name**: Sets the name of the chart
- **Layout**: Which side of the typeset character to show the label
- **Cell Margin**: The margin around the character within the cell
- **Alignment**: How to align the characters within the cell. Selecting *center* centers each character individually, disabling the centering option allows setting a manual offset from the alignment of the label to enable consistent baseline positioning
- **Label Scale**: Sets the scale of the label text

### Chart Data

The main panel shows pairs of text fields arranged in a grid. The top field of each pair defines the label, while the bottom field is used as the parser input. If both fields are empty or contain the same value, editing the label field will also edit the parser input field.

### Preview

Clicking the preview button on the top right switches between edit and preview mode. In preview mode, additional buttons for redrawing the preview and for exporting the rendered result are also shown