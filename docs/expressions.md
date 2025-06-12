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

## Condition Expressions

Condition expressions are used in conditions to select character variants. They allow complete traversal of the parsed character hierarchy and are much more powerful than basic conditions.

### Types

Values in condition expressions are one of the following three types:

- **Boolean**, true or false. Can be converted to numeric.
- **Numeric**, represented as a signed integer. Can be converted to boolean.
- **String**, used for character names. Can not be converted to other types.

Strings can only be used in comparisons. The final result is converted to a boolean and must therefore be either a boolean or numeric value.

### Context Values

The following values are available as keywords to access information about the current character and its context.

| Keyword     | Value                                                                                                            |
|-------------|------------------------------------------------------------------------------------------------------------------|
| `name`      | The character name                                                                                               |
| `container` | The name of the container which the current character is contained in. Condition fails for top level characters. |
| `size`      | The number of characters in the current container (or top level)                                                 |
| `pos`       | The position of the current character within its container (or top level)                                        |
| `depth`     | The number of levels of hierarchy the current character is under                                                 |
| `line`      | The current line number                                                                                          |
| `line_pos`  | The position of the current character within the current line                                                    |

### Traversal Functions

Traversal functions allow accessing different characters within the hierarchy.

| Function            | Accesses                                                                                                               |
|---------------------|------------------------------------------------------------------------------------------------------------------------|
| `parent(<expr>)`    | The current character's parent                                                                                         |
| `$<sub>(<expr>)`    | A container called `<sub>` within the current character. The position within the subcharacters is initialized at zero. |
| `at[<idx>](<expr>)` | The character at the index `<idx>` relative to the current character in the current container                          |

The argument of each of these functions is in turn an arbitrary condition expression, which is applied at the character selected by the traversal and its result returned.
This means that traversal can be used to simply retrieve values and compare them at the origin context, or perform the comparisons within the traversal function.
For example, to access a character at index 2 within a container called `con0` in the current character's parent and compare its name against `example`, the following are equivalent:

```
parent($con0(at[2](name))) == "example"
parent($con0(at[2](name == "example")))
```

### Boolean Operations

The following are supported:

- Or (`||`)
- And (`&&`)
- Not (`!`)

### Arithmetic Operations

The following are supported:

- Addition (`+`)
- Subtraction (`-`)
- Multiplication (`*`)
- Modulo (`%`)


### Comparisons

The following comparisons are supported:

- Equal (`==`)
- Not Equal (`!=`)
- Less Than (`<`)
- Less Than or Equal (`<=`)
- Greater Than (`>`)
- Greater Than or Equal (`>=`)

### Precedence

The following precedence order is applied:

- Parentheses, unary operators, traversal functions
- Modulo
- Multiplication
- Addition, subtraction
- Comparisons
- And
- Or