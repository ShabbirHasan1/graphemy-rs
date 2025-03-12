# Parsing

Parsing in *Graphemy* is customizable using user-defined parser rules. Rules may be of various types, documented further below, which are ordered in priority order. The parser follows the following sequence of steps when attempting to parse a string:

1. Attempt to parse a character from the string
2. If a parser rule is unable to parse a character, advance to the next rule
3. As soon as a parser rule has found a character in the string, remove the corresponding part of the string and return to 1., starting from the first parser rule
4. If no parser rule finds a character in a string, return an error

Rules may decompose the string input and pass parts of it back to the main parser, allowing nesting of parser rules, however the same parser rule may not be immediately nested within itself.

### Abstract Character Representation

In several places, a textual representation of the abstract character structure is used. This representation may either be simple the character name if there are no sub-characters, or:

```
outer_character(inner_1: a, inner_2: [b, c, d(nested: e)])
```

In the specification of a hierarchical character, the name is followed by parentheses containing a mapping of container names to sub-character names. Some containers may contain multiple sub-characters, enclosed in square brackets, as shown in `inner_2` in the above example. These definitions may be nested, as shown by the final sub-character in the example.

## Basic Rules

The simplest rule type are basic rules, also referred to as substring rules. These rules contain a list of explicit substrings which the beginning of the parsed string will be scanned for. In the simplest form, this may just be a space-separated list of all the available character names.

Optionally, each substring may also specify a character (using the character representation explained above) to map to, separated by a colon. This allows mapping characters with diacritics and the like to easier-to-use names, or to hierarchical characters.

## EBNF Rules

EBNF rules are a good tradeoff between simplicity and power and are recommended for most use cases. They allow specifying the parser behavior in an easy to read format, with named character classes and nested parsing rules. The detailed syntax is listed on the **EBNF Rules** help page.

## Script Rules

Script rules require the user to manually implement most of the parsing logic, which significantly increases complexity but also allows almost complete freedom in the kind of romanization systems that can be handled. Details can be found on the **Script Rules** help page.

## Regex Rules

> **NOTE:** Regex rules are mostly a leftover from early prototypes of graphemy. You should probably be using other rule types instead.

These rules contain a single regular expression which is matched to the parsed string. The Regex must contain one named top-level match group, which will be used to determine the name of the character to map the result to. 

Further named match groups within the top level group are used to populate the sub-characters, with group names mapping to container names and the contents of the matched group being passed back to the main parser to determine the container contents.

The nested groups may be repeated (Regex characters `*`, `+`), which is handled as each time the group's matches being handled by a separate call to the main parser and then concatenated.

# Parser Editor

The parser editor is opened using the *Parsing* button in the main window menu bar. It shows a list of parser rules on the left, the current parser rule in the center, and a parser testing field at the bottom.

## Rule List

On the right is the rules in the current project's parser configuration. Note that selecting a different rule will discard any changes made to the currently selected rule.

## Testing Area

At the bottom, the parser testing area can be used to test the current parser settings. The result of the parser will be displayed below in the abstract character representation described above. If the input can't be parsed or there is an error reading the parser rules, an error message is displayed instead.