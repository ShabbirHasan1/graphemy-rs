# Character Definitions

## Variants

Each character may have multiple named variants, which are selected using context conditions. Each variant may have the following conditions:

- **Hierarchy Depth**: Matches if the character is at the specified level of nesting within a hierarchical character.
- **Container Name**: Matches if the character is within a container of the specified name.
- **Container Position**: Matches if the character is at the specified index within a container. Negative indices are counted from the end of the container. Note that the top level of the string also defines the container position by the position within the overall list of characters to typeset.

A variant is valid if all of its conditions match. When typesetting, each character uses the first variant which is valid in the given context.

## Components

Each variant is a *character structure* consisting of a number of *components*. Components may be containers (references or containers) or drawables (paths). All components are named.

### References

A reference is a special type of container which contains at most a single sub-character.

### Containers

A container may contain multiple sub-characters, which are typeset by the same typesetting algorithm as the main text typesetter. Other types of containers may be added at a later time.

### Paths

Paths are the final visual elements that get drawn to the screen. A path consists of path components, which may be lines or bezier segments. Paths are individually configurable to select stroke and fill. Stroke types are set up in the settings window.

## Next Character Positions

The position of the following character is determined by the next character positions associated with each character. These may be selected using conditions as with character variants.

## Position Specifications

By default, most positions are specified relative to the origin point of the character structure. However, alternate anchors allow adapting characters to the contents of any containers they may contain. Positions may be anchored to the following:

- **Origin**: The default, static position relative to the coordinate system of the character structure.
- **Bounding Box**: Positions the character relative to the bounding box of the character. The bounding box is calculated as the minimum to contain all components, including all sub-characters. Components which use the bounding box to anchor their position are included from the bounding box calculation. The anchor point may be set to any relative point within the bounding box, and may use the origin coordinates in either *x* or *y* directions.
- **Sibling Origin**: Anchors to the position of another component within the same character structure.
- **Sibling Bounding Box**: Anchors to the bounding box of another component within the same character structure.