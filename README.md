# graphemy

a tool for **graphem**ic blas**phemy**, i.e. creating writing systems that are hard or impossible to create as fonts.

## planned features

### immediate future

the current state is "barely usable". for the first release, i'm planning to add at least the following:

- ~~syllable structure based parser rules~~
  - ~~more useful error reporting on ebnf parse errors~~
- ~~better path editing (add/remove/convert segments~~)
- ~~selections in the character editor~~
- ~~user documentation~~
- ~~modified status detection on all components, not just character editor~~

### long term plans

- script based parsing (rhai?)
- parser syntax highlighting
- advanced stroke options
- circle arcs (standalone or as path segments)
- more robust typesetting (draw valid characters on error instead of nothing)
- line/paragraph typesetting algorithm
- gui polish
- get people to actually use it

## compilation

it's rust, just do `cargo run` or whatever.