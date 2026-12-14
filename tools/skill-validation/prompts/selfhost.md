Read `skills/sigil-author.md` and `brief.md`.

This repository has no design yet. Write the design the brief describes, one file per layer under `design/`, then compile it to IR and bindings with `sigil sync` following every rule in `skills/sigil-author.md`.
Bind each `Rule` (`ImplementsRule` and `TestedBy`) against the real source and test files in this repository, then verify with `sigil fmt`, `sigil check` and `sigil brief`.
Do not touch `.sigil/`.
