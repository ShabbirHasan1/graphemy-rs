# Number Parsing

> **Note:** The number parser is only partially implemented. Currently only positive integers and base-10 input are supported.

Number parsing rules allow easy conversion and typesetting for arbitrary mixed-base number systems. Specifying a number parser involves defining some parameters of the parser and optionally additional control over how digits are mapped to characters using *mappers*.

## Input

Number parsers parse any number, with an optional configurable prefix. Additionally, the number may be suffixed by

```
:[<input radix>][.<precision>]
```
Where `<input radix>` specifies the input radix (currently only `d` for decimal suppported) and `<precision>` specifies the number of fractional digits (currently not implemented).

## Parameters

### Radix

The core of the number parser is the radix specification, defined as:

```
radix = <radices> [. <fractional radices>] ;
```

Where `<radices>` is a space separated list of radix or radix group specifications. A radix is specified by an integer, while a radix group is a pair of parentheses surrounding another space-separated list of radices or radix groups. For example, to specify a base-60 system where each digit is separated into a base-10 digit and a base-6 digit, the specification would be:

```
radix = (6 10) ;
```

Each radix or radix group may also add a mapper specification by suffixing it with a mapper identifier, separated by the character `@`. In the above example, to use a different digit mapping for the base-6 digits, and wrap each group of two digits in a wrapper character, the following specification might be used:

```
radix = (6@base6 10)@group ;
```

See the **mappers** section of this page for more details on how to use mappers.

### Prefix

Number parsers may be configured to check for a specific prefix before a number, allowing multiple number parsers to be used selectively. To specify a prefix, the parameter `prefix` is used:

```
prefix = <my prefix> ;
```

### Container

By default, the generated characters are placed into a container `contents` within a character named `number`. This behavior can be changed by specifying the container:

```
container = <character>: <container> ;
```

Where `<character>` is a character name, optionally a full character specification as described in the **Parsing** section. `<container>` is the name of the container within this character description, which will be overwritten if it is already defined in the character specification.

## Mappers

To allow flexibility in how digits are mapped to character definitions, each radix or group in the radix specification can use separate mapping logic by assigning mappers. Mappers may be assigned to multiple digits, however as groups and individual digits use different mapper specifications they may not be mixed between those.

The default behavior for individual digits is to use the value of the digit in decimal, and the default behavior for groups is to flatten all unmapped groups into a single list of characters (which is then inserted into a container).

Note that a group containing a single digit is not equivalent to a single character, as they allow different mapper behavior.

### Prefix Mappers

A mapper may be configured to add a prefix:

```
@<mapper> prefix <prefix> ;
```

This will add `<prefix>` before every digit using the mapper `<mapper>`, so *0* will be mapped to the character named `<prefix>0`, etc.

For example, in the base-60 example above, the base-6 digits might be mapped as:

```
@base6 prefix 6_ ;
```

### Explicit Mappers

A mapper may be specified to map digits to characters by explicitly listing the mappings:

```
@<mapper> map
    <from> -> <to>
    <from> -> <to>
    ...
    <from> -> <to> ;
```

Where `<from>` is a digit this mapper is expected to encounter and `<to>` is a character specification as described in the **Parsing** section. Digits not found in the mapping will simply use their value as the character name, as they would without a mapper.

### Container Mappers

To wrap all digits generated in a group into a container within a sub-character:

```
@<mapper> [pad] <container> in <character> ;
```

Where `<container>` is a container name to use within `<character>` which is a character specification as described in the **Parsing** section. If `pad` is specified, the digit group will be padded with zeroes even if it is the leftmost digit.

### Multi-Container Mappers

To wrap digits generated in a group into multiple containers within a sub-character:

```
@<mapper> [pad] (<container> <container> ...) in <character> ;
```

Where `<container>` is a container name to use within `<character>` which is a character specification as described in the **Parsing** section. The number of container names given must be equal to or greater than the number of digits or groups within the group this mapper is applied to. If `pad` is specified, the digit group will be padded with zeroes even if it is the leftmost digit.

For example, in the base-60 example above, groups might be mapped as:

```
@group (base6 base10) in digit_group ;
```

### Overrides

It is possible to add special case overrides to mappers with the following syntax:

```
@<mapper> case <value> : <character>;
```

Where `<character>` is a character specification as described in the **Parsing** section and `<value>` matches the structure of the digit or digit group mapped. This means that it contains the same number and size of elements if it is a group. For example, to use a special case for a group of *00* in the base-60 example above, an override could be specified as:

```
@<group> case (0 0) : double_zero;
```