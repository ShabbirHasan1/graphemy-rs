# Character Editor

The character editor is opened by clicking on a character in the character selector on the right side of the main window, or clicking the **+** button at the bottom of the character selector to create a new character. Characters may be deleted or duplicated using the context menu on the character selector panel.

At the bottom of the window, there are buttons to save the character and cancel (discarding any changes to the character).

## Top Panel

At the top of the character editor is the character name and variant panel.

### Character Name

The text field at the top left of the editor allows changing the character name. Changes are only applied when the character is saved.

### Variant Options

Next to the character name field, a drop down menu allows selecting the character variant to edit. The **⚙** and **+** buttons allow editing variant options and adding new variants respectively.

The variant options panel allows renaming variants and configuring their conditions. Click the **+** button to add a condition and the **-** button on a condition to remove it. Clicking the condition type opens a drop down menu to change it, and depending on the condition type inputs for condition parameters appear on the right of the condition type.

## Component List

On the right side of the character editor, all components in the current variant are listed. Clicking one shows additional options for the selected component in the details panel at the bottom. Next character positions are also shown under the components. The context menu in this panel allows deleting components and next character positions.

Below the component list, buttons for creating new components (and next character positions) can be found. Pressing these buttons enables a component placement mode where the new component can be placed in the character preview.

## Character Preview

In the center of the editor, a preview of the selected variant is shown. Paths are shown as abstract representations without any stroke or fill. Other components are shown color coded, with references green, containers red, and next character positions blue. If a component is selected and anchored to something other than the character origin, a line connecting it to its anchor point is shown.
The character bounding box is also shown in the preview.

Components and nodes of paths can be dragged around within the preview.

When adding a new component, a preview is shown and clicking will place it. Placing new paths follows a similar concept, with left clicks used to place new nodes and right clicks ending the path. Dragging the mouse when placing a node converts the new segment (and the next one) to a bezier segment.

When placing and moving components and path nodes, all positions are snapped to a subdivision of the character grid which is automatically adjusted based on the current zoom level. There currently is no option to disable snapping, but more precise positions can be achieved by manually entering values in the component details panel or simply zooming to use a finer grid.

When editing paths, hold down control (command on mac) to enable alternate editing behavior. By default, dragging nodes will drag their control points along and dragging control points will not affect anything else; in the alternate mode dragging nodes does not affect anything else and dragging control points moves the opposite control point (if applicable) to the opposite side of the node.

## Selections

Clicking components or path nodes in the preview selects them, clicking and dragging allows selecting multiple objects. Holding shift while selecting adds to the current selection instead of replacing it.

Clicking components in the component list selects all of the related objects in the preview, allowing easy selections for moving around entire paths. Holding down shift also adds to the selection here.

## Component Details Panel

If a component is selected, details are shown below the character preview. This allows editing the component name, which is used to populate containers and references, and edit the position(s) of the component. For paths, the position of each node of the path is shown separately.

### Position Anchors

Clicking the **⚓** button opens a menu for selecting the position anchor. When selecting an option relative to a sibling component, the component in question must also be selected. Note that removing a component referenced in a position anchor will prevent the character preview from resolving positions, and the anchor in question must be reset to restore the preview (and the capability for the character variant to be rendered).

Positions anchored relative to a bounding box additionally show two sets of a checkbox and an adjustable value, one each for the *x* and *y* directions. Each of these allows configuring the relative position within the bounding box, with 0 corresponding to the left/top and 1 corresponding to the right/bottom. Unselecting the checkbox will anchor the position to the origin in the relevant direction instead.

### Paths

Paths show options for selecting stroke types (configured in the settings window) and enable fill on the path.

### Next Positions

Next character postitions additionally show a condition list, similar to that for character variants.