# Plan: review of clue weakening in `ClionsIsland03`

The student designs how `ClionsIsland03` (`crates/islands/src/clions_island_03.rs`) builds its weakened clues in `new`. The AI reviews the design only: no code is generated, and the parts of the file that are unfinished (mooring, `ask_clue`, history) are not reviewed.

1. Read `new` and the helpers it uses, the `Clue::weaken` implementation in the common code, the `Island` contract and the clue section of the Protocol document.
2. Give feedback on the first version (fixed `[Clue; 4]` with amounts `[m, 2m/3, m/3, 0]` and `m = largest_ok(clue, R, R/2)`).
3. Give feedback on the revised version (`max_weakening` per variant, `build_clues` with deduplication).
4. Record the questions and answers in `result.md`.
