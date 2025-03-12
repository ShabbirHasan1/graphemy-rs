# EBNF Rules

EBNF rules are based on an Extended Backus-Naur Form syntax description. The syntax used does not directly follow any pre-existing EBNF variant, but takes inspiration from several while adding additional options specific to Graphemy. These rules allow defining character classes and nestable rules.

## Classes

Classes are specified by a name, followed by a double colon, a space-separated list of characters in the class, and terminated by a semicolon as follows:

```
class_name :: a b c d any_string "can include spaces" ;
```

Logical characters in a class may be multiple characters long. Values containing spaces and other special characters should be enclosed in double quotes.

The characters specified in a class are automatically sorted to prioritize matching longer characters.

## Rules

Each rule begins with a rule name and an equals sign. The rule name corresponds to the root character name this rule will produce. After the equals sign, elements to match the input string are listed. Rules may stretch over multiple lines and are terminated by a semicolon.

A matching rule will result in a character with the name of the rule with any sub-character slots filled as defined by the mapping operators within the rule.

All rules are greedy, and parsing may fail if a rule consumes too much of the input.

### Placeholders

To match other rules or character classes, placeholders of their names are inserted as an element of the rule.

A matching character class placeholder will output the string it matched as a parsed character, while a matching rule placeholder will output the result of the rule match.

Name collisions between rules and classes should be avoided, but if there is one, character classes are prioritized.

### Mapping Sub-Characters

To map the results of an element to a sub-character slot, use the following syntax:

```
mapping = elem -> slot_name ;
```

The same slot name may be mapped to multiple times in a rule, with the results being combined into a container of multiple sub-characters. Similarly, if a repetition or concatenation element is assigned to a slot and contains multiple parsed characters, it creates a container slot in the parsed character.

### Repetition and Optional Elements

Repetition and optional operators follow the conventions of regular expression syntax:

- `*` for zero or more instances
- `+` for one or more instances
- `?` for zero or one instance
- `{m,n}` for between `m` and `n` (inclusive) instances

These operators must immediately follow the element they are marking without any spaces.

```
any = elem* ;
at_least_one = elem+ ;
optional = elem? ;
one_or_two = elem{1,2} ;
```

### Match and Replace

The colon operator `:` will match whatever is on the lefthand side and place a string literal on the righthand side into the parser output regardless of the matched content.

```
if_any_then_a = elem:"a" ;
```

This can be used to create fallback cases by matching the empty string:

```
if_none_then_a = elem1 ( elem2 | "":"a" ) ;
```

Note that care needs to be taken when using this construction to prevent the rule matching an empty string, as this is invalid and could lead to the parser looping forever.
In the above example, `elem1` needs to match and therefore an empty match cannot occur as long as `elem1` cannot match an empty string either.

### Lookahead

By prefixing an element with `>>`, its presence will be checked but no characters will be removed from the input string. The marker and element must not have any whitespaces between them

```
lookahead = >>elem ;
```

### Raw

By default, repetition and concatenation turn their results into individual parsed characters in the final output. To instead return the raw input string that an element matched, prefix it by `#`. In most cases, this will be combined with some form of grouping.

```
raw_string = #(elem+) ;
```

### Literal

Literals are enclosed by double quotes and match the exact string they contain within the input. By default, they don't return the matched string; If that behavior is desired, they can be combined with a raw match operator.

```
literal = "any string, escaping \"" ;
```

### End of Input

The special token `\Z` (optionally `\z`) matches the end of the input.

### Alternatives

To match one of several elements, list them separated by the `|` character. Additional whitespace is optional. The first listed element which matches will be used.

```
alternative = elem1 | elem2 | elem3 ;
```

### Concatenation

To match multiple elements in succession, they are juxtaposed separated by whitespace.

```
concatenation = elem1 elem2 elem3 ;
```

### Grouping

To group elements, enclose them in parentheses.


## Precedence

Operations have the following precedence order:

1. Grouping, Literal, Placeholder, End of Input
2. Repetition, Lookahead, Raw, Replace
3. Mapping
4. Concatenation, Alternatives


Order of operations within a group on this list is undefined and may cause the rule to parse incorrectly or fail to parse.
Use parentheses when combining operators at the same level.