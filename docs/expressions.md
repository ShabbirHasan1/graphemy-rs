# Expressions

Expressions are currently supported for position anchors. Conditions are planned to eventually receive their own expression system.

## Position Expressions

Position expressions are expected to operate on coordinates and therefore operate entirely in floating point values.

### Basic Operations

The following operations are supported:

- Addition (`+`)
- Subtraction (`-`)
- Multiplication (`*`)
- Division (`/`)
- Modulo (`%`)

Addition and subtraction have lower precedence than the other operations, otherwise operations are performed left to right.

Parentheses can be used to group operations.

### Comparisons

The following comparisons are supported:

- Equal (`==`)
- Not Equal (`!=`)
- Less Than (`<`)
- Less Than or Equal (`<=`)
- Greater Than (`>`)
- Greater Than or Equal (`>=`)

Comparisons return 1.0 for true and 0.0 for false. They have low precedence and must be enclosed in parentheses unless the expression consists only of a comparison.

### Accessors

Accessors may be used to access data on the content and layout of the current character.
At the top level, the bounding box of the current character can be accessed with the following:

| Bounding Box Accessor | Coordinate Accessor | Example     |
|-----------------------|---------------------|-------------|
| `bb`                  | `.x(<value>)`       | `bb.x(0.5)` |
|                       | `.y(<value>)`       | `bb.y(1.0)` |

The value in the accessor function specifies the linear interpolation parameter over the width of the bounding box along the specified coordinate direction.

Components within the character structure can also be accessed by prefixing them with `$` before adding accessors:

| Component Accessor | Value Accessor | Coordinate Accessor | Example            |
|--------------------|----------------|---------------------|--------------------|
| `$<name>`          | `.bb`          | `.x(<value>)`       | `$con0.bb.x(0.0)`  |
|                    |                | `.y(<value>)`       | `$con0.bb.y(0.1)`  |
|                    | `.pos`         | `.x`                | `$con0.pos.x`      |
|                    |                | `.y`                | `$con0.pos.y`      |
|                    | `.size`        |                     | `$con0.size`       |

The `.bb` accessors work as they do for the character bounding box, except applying to the component bounding box.

The `.pos` accessors return the origin position of the component in the relevant coordinate direction.

The `.size` accessor returns the number of sub-characters contained in the component.

### Functions

Minimum (`min()`) and maximum (`max()`) functions are available. Both functions take two or more comma-separated arguments.