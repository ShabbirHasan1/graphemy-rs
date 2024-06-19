# Introduction

*Graphemy* is an editor and typesetting system for conlang writing systems. It has three major systems:

- The **Parser** accepts regular text and converts it into an internal abstract representation of the structure of characters in the target writing systems.
- The **Typesetter** matches the parsed abstract characters to drawable character structure definitions, resolves them into vector graphics and outputs the result as SVG data or displays it on the screen.
- The **Editor** allows setting up the parser settings and character structure definitions for languages.

## Hierarchical Characters

The core concept of *Graphemy* is that of a hierarchical character. The word *character* here refers not necessarily to the same conception as what the target language thinks of as a character. At the largest scale, an entire line of text or an entire word may be represented by a *Graphemy* character, while at the smallest scale a diacritic or other mark may also be one.

Each character may contain multiple named slots for sub-characters, which in turn may contain further sub-characters, and so on. For example, in a featural syllabary, the hierarchy of characters may look as follows:

- Word
  - Syllable
    - Onset consonant
    - Vowel
    - Coda consonant

With each word containing multiple syllables. At the typesetting stage, characters can be selected from multiple variant depending on their context, so consonants could have separate onset and coda forms, and extra markings could be added to first or last syllables within a word.

The key requirement to implementing a writing system is its representation in this hierarchy and the specification of the parser to generate it from the input text.

## Suitability

If a writing system can be implemented as a font, *Graphemy* probably is not suitable for it due to its higher complexity and more limited use.