# Script Parser Rules

For scripts which are more complex than what can be represented by EBNF rules, Graphemy implements a scripting interface allowing users to write flexible custom parsers. This scripting system uses [Rhai](https://rhai.rs/) with some custom syntax extensions specifically for the usecase.

## Script Requirements

The script must contain a main function with the following format, which will be called from Graphemy:

```
fn main(s) {
    parser;
    ...
    parse_result(<result>, chars_used);
}
```

Where `<result>` is the generated parsed character. This must be of the appropriate type, handled using the functions explained below. `parser` is a custom command which sets up the internal state (`chars_used`).

Other functions may be used freely within the script. To access the parser state within a function, the Rhai `call!()` syntax may be used.

## Parser Result Types

The results of script parser use a data type exposed to the Rhai engine with the following API:

```
new_char(<name>)
```
Creates a new abstract character with the given name. `<name>` must be a string.

```
<ch>.add(<slot_name>, <character>)
```
Adds a sub-character `<character>` to the slot named `<slot_name>` within character `<ch>`.
`<ch>` must be a character created with `new_char`, `<slot_name>` must be a string and `<character>` may be either a character created with `new_char` or a string.

If the slot is already populated, the new sub-character will be added to it instead of replacing the current contents.

If `character` is a unit type `()` (i.e. the result of a failed match), the script will fail, which may be used as a shorthand for the parser to not match.

```
ch.try_add(<slot_name>, <character>)
```
As `add`, but if `<character>` is a unit type the operation is ignored. This is useful when filling optional slots.

## Custom Commands

In addition to the full Rhai language, script parsers also support the following custom commands:

```
parser
```
Initializes the parser state, should be called once at the beginning of the main parser function.

```
charclass <name> :: <array>;
```
Defines a character class named `<name>` using an array of strings `<array>`. Note that this is mostly a convenience command which sorts the array given to it by descending length and assigns the result to a variable of the given name. The `match` and `lookahead` commands accept any expression which results in an array of strings, so using this command is entirely optional.

```
match <cc>
```
Matches and consumes one character in the character class `<cc>` and returns the matching character as a string. If no match is found, a unit value is returned. `<cc>` may be any array of strings and is not required to be declared using the `charclass` command.

```
lookahead <cc>
```
Matches, but does not consume one character in the character class `<cc>`, returning `true` on a match and `false` otherwise. `<cc>` may be any array of strings and is not required to be declared using the `charclass` command.

```
rewind <str>;
```
Replaces `<str>` in the input string and adjusts the parser state accordingly. `<str>` should be the result of the most recent `match` command which was executed, and multiple `rewind` commands should always follow the reverse order of `match` commands. Concatenating a number of match results and rewinding the resulting string will also produce expected results. Using `rewind` in any other way may lead to unpredictable behavior including crashes.

```
checkpoint <name>;
```
Stores the current parser state in a checkpoint accessible by `restore` commands with the name `<name>`.

```
restore <name>;
```
Restores a previous checkpoint created with the same `<name>`.

### Internals

`match` and `rewind` modify the input string `s` and the consumed character count `chars_used`. These are accessible to the user, allowing direct manipulation if desired, however care must be taken when doing so to ensure a sensible result.

## Common Patterns

### Mandatory Element Shorthand

When a part of the input string is required to be present, the corresponding match can be directly used as an argument when constructing characters. If the match fails, the entire script will fail.

```
let ch = new_char(match C);
ch.add("vowel", match V);
```

### Parse Until Character

#### Non-Consuming
```
while !(lookahead ["a"]) {
    ...
}
```

#### Consuming
```
while (match ["a"]) == () {
    ...
}
```

### Find Syllable Boundary

To prioritize filling onset consonants, a coda consonant can be rewound if it is not followed by another consonant. This example assumes that a character class `C` is defined and a character `ch` is being constructed.
```
    let coda = match C;
    if !(lookahead C) {
        rewind coda;
        coda = ();
    }
    ch.try_add("coda", coda);
```