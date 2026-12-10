Read `skills/sigil-author.md`.

The `.sigil` design in this workspace is approved. Compile it to IR and bindings with `sigil sync` following every rule in `skills/sigil-author.md`.
Bind every exposed interface tag and every emitted `Rule` (`ImplementsRule` and `TestedBy`) against the real source and test files in this repository, then verify with `sigil check`.
