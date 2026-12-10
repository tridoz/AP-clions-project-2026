# Result: review of clue weakening in `ClionsIsland03`

AI tool: Claude (Claude Opus 5.5). No code was generated or changed. Only the weakening design (`new`, `largest_ok`, `max_weakening`, `build_clues`) was reviewed; the unfinished parts of the file were ignored at the student's request.

## Changes made
Only the agent record under `.agents/plans/plan-2026-12-10-001/`.

## Validation performed
- Read `crates/islands/src/clions_island_03.rs` (both versions).
- Read `Clue::weaken` and `Clue::is_weaker_than` in `Common_Code-AP_2026/src/clues/src/lib.rs`: Within adds to the radius, Beyond subtracts (saturating at 0), HalfPlane relaxes the bound, Nearer multiplies the `a → b` vector and returns the clue unchanged for `times < 2` or `a == b`; only Nearer can fail.
- Read the `Island` trait in `Common_Code-AP_2026/src/islandtrait/src/island.rs`: a weakening must keep the variant and contain the original region; the original must eventually be given; `has_more_to_offer` is false once the original was given.
- Read section 6 of `protocol.pdf`: it gives `weaken` a `WeakenError` (`CoordinateOverflow`, `OutsideMap`, `TimesTooLow`, `SameCoordinates`), while the common code currently returns `Result<Clue, String>` and `Ok(self)` for `times < 2` and `a == b`.
- Checked the existing test by hand: `a = (0,0)`, `b = (3,0)`, radius 12: `times = 4` gives `(12,0)`, on the edge; `times = 5` gives `(15,0)`, outside. `Some(4)` is correct.
- Nothing was compiled or run (the file does not compile yet, by design).

## Questions and answers

### Q1. Is the way `new` handles clue weakening okay? (first version)
Design: `m = largest_ok(clue, R, R/2)`, amounts `[m, 2m/3, m/3, 0]`, stored in `[Clue; 4]`, falling back to the original if `weaken` fails.
A. Precomputing the tiers once in `new`, indexed by how many clues a ship has received and ending on the original, is a good design. Problems found:
1. One scale for all variants, but `weaken` is additive for Within/Beyond/HalfPlane (so `largest_ok` always returns the cap for them) and multiplicative for Nearer.
2. Tiers can coincide: Nearer amounts 1 and 0 both return the original; small maps give `[1, 0, 0, 0]`; Beyond saturates at radius 0, so several tiers collapse. The promise "stronger clue each time" breaks.
3. Amounts depend on the map, not on the clue: the weakest tier can cover the whole map.
4. Falling back to the original on `Err` would hand out the full clue as the weakest tier (not reachable with those amounts, since Nearer weakening is monotone on a convex map, but fragile).
5. Minor: `largest_ok` returns `Some(1)` for any Nearer once the cap is at least 1, so 1 effectively means "cannot be weakened".

### Q2. Feedback on the revised weakening (second version)
Design: `max_weakening` per variant (Within: half the gap between the radius and the radius that covers the whole map; Beyond: `radius / 2`; HalfPlane: `R`; Nearer: `largest_ok(clue, R, R/2)`), amounts `[m, 3m/4, m/2, m/4]`, skipping failures, results equal to the original and repeats, then appending the original.
A. The revision fixes the main problems of Q1: amounts now depend on the variant, failures are skipped rather than replaced by the original, duplicates and no-op weakenings are dropped, and the original is always last, which satisfies the contract. Within and Beyond keep their weakest tier informative. The code is also robust to the Protocol's version of `weaken` (an `Err` for `TimesTooLow` is skipped like an `Ok(self)`). Remaining points:
1. HalfPlane relaxes by `R` whatever the bound is. For `AtLeast(k)` with `k <= 0` (or `AtMost(k)` with `k >= 0`), the weakest tier covers the whole map and carries no information; the `!= original` filter does not catch this. The same "half the gap to the map edge" idea used for Within would fix it (gap `k + R` for `AtLeast`, `R - k` for `AtMost`).
2. `Clue` is `#[non_exhaustive]` and comes from another crate, so `max_weakening` needs a wildcard arm. Decide its policy on purpose (e.g. no weakening, only the original).
3. The number of clues now varies from 1 to 4: the doc comment ("total of 4 clues") and the `amounts` comment ("last's clue amount is 0") are out of date, and `ask_clue` / `has_more_to_offer` must use the vector's length. The total wait before the full clue also varies by island; decide whether that is acceptable or whether the cooldown should depend on the number of tiers.
4. Nearer uses a cap of `R/2` while the other variants use "half of what is possible"; for consistency it could be half of `largest_ok` with cap `R`. Minor.
5. In the Within arm the trailing `;` makes the block return `()` (noted only because it is in the weakening logic).
6. Suggested tests for `build_clues`: the last clue equals the original; the length is 1 to 4; each clue is strictly weaker than the next (`is_weaker_than`); edge cases: Beyond with radius 0 or 1, Within that already covers the map, HalfPlane with the bound at or outside the edge, Nearer with `b` next to the edge or `a == b`.

### Q3. Explain the HalfPlane point (Q2, item 1) better, with an example
A. On a map of radius `R`, every coordinate (q, r or s) takes the values `-R..=R`. A `HalfPlane { axis: Q, bound: AtLeast(k) }` rules out the columns `q = -R ..= k-1`, which is `k + R` columns; relaxing it by `amount` gives `AtLeast(k - amount)`, which rules out `k + R - amount` columns. Once `amount >= k + R` it rules out nothing. `AtMost(k)` is the mirror case with `R - k` columns.
Example, `R = 12`, original `AtLeast(-3)` (rules out 9 columns, q = -12..=-4). With `max_weakening = R = 12` the amounts are `[12, 9, 6, 3]`, giving `AtLeast(-15)` (rules out 0 columns), `AtLeast(-12)` (0), `AtLeast(-9)` (3), `AtLeast(-6)` (6), then the original (9). The first two clues are true on every cell, yet they differ from the original and from each other, so neither filter removes them. A ship gets two useless clues and still waits the cooldown for each.
With "half the gap", `max = (k + R) / 2 = 9 / 2 = 4`, amounts `[4, 3, 2, 1]`: `AtLeast(-7)` .. `AtLeast(-4)`, ruling out 5, 6, 7, 8 columns, then the original's 9. Every tier is informative and stronger than the previous one.
For `k > 0` the fixed `R` is not useless but still uneven: `AtLeast(5)` relaxed by 12 is `AtLeast(-7)`, which rules out 5 of the original 17 columns. If the bound is at or beyond the edge (`k <= -R` for `AtLeast`), the gap is 0 or negative: the clue is already true everywhere, and a saturating subtraction gives no weakening.

### Q4. Feedback on the updated HalfPlane weakening
Design: `gap = k + R` for `AtLeast(k)`, `R - k` for `AtMost(k)`, computed in `i64`, clamped at 0, converted to `u32` (0 on failure), halved.
A. The formula is correct and matches Q3 (for `AtLeast(-3)`, `R = 12`: gap 9, max 4, tiers `AtLeast(-7)` to `AtLeast(-4)`, then the original). Computing in `i64` cannot overflow, `max(0)` handles a bound at or past the edge, and `try_from(...).unwrap_or(0)` cannot panic. `Bound` is not `#[non_exhaustive]`, so the two-arm match is complete. Halving keeps the weakest clue informative (it still rules out about half of the original's columns); a gap of 1 gives no weakening, which is correct.
Points:
1. `use clues::Bound` will not build outside tests: in `crates/islands/Cargo.toml`, `clues` is only a `[dev-dependencies]` entry, and `islandtrait::types` re-exports `Clue` but not `Bound`. `clues` must become a normal dependency (check with the teammates first if the Cargo.toml is not the student's own).
2. Minor: a gap that does not fit in `u32` falls back to 0 (no weakening). It can only happen when the bound lies far beyond the opposite edge, i.e. a clue that no cell satisfies, which the Chart never generates; a comment saying so would make the fallback intentional.
3. Still out of date (from Q2): the comment on `amounts` and the "total of 4 clues" doc comment.

### Q5. Can the HalfPlane weakening work without touching Cargo.toml?
A. Not cleanly. To match on `Bound::AtLeast(k)` the code must name `Bound`, and the only crate that exports it is `clues`: `islandtrait::types` (at the pinned rev `940ae81`, the same as the local Common Code checkout) re-exports only `Clue`, `Params`, `Round`, `Seed` and `ShipId`. Workarounds considered:
- Probing with `holds` on the six map corners (a weakened half-plane is true everywhere exactly when it holds on all six corners, since each coordinate reaches -R and R at a corner): this needs `Cell` to build the corners, and `geometry` is also only a dev-dependency, so it has the same problem.
- Parsing the `Display` / `Debug` text of the clue: possible, but fragile, because it depends on wording another team controls. Not recommended.
- Asking the Common Code group to re-export `Bound` and `Axis` from `islandtrait::types`: the cleanest long-term option, but it needs a new rev, so Cargo.toml changes anyway.
Recommendation: move `clues` from `[dev-dependencies]` to `[dependencies]` in `crates/islands/Cargo.toml`. It is a one-line change, and the workspace already pins `clues` at the same rev as `islandtrait`, so no new version is introduced. The file's history shows only teammates' commits (filippo-nassini, dragosbaiu), so per AGENTS.md the student should ask them, or have one of them make the change.

### Follow-up: `clues` moved to `[dependencies]`
After agreeing with the team, the student moved `clues = { workspace = true }` from `[dev-dependencies]` to `[dependencies]` in `crates/islands/Cargo.toml` (no version change). Checked with `cargo tree --offline -p clions-islands`: `clues` resolves to a single package at rev `940ae81`, shared with `islandtrait` (so `clues::Bound` is the same type used inside `Clue`); `cargo tree -d` reports no duplicate crates; `Cargo.lock` is unchanged.

### Instruction to record the conversation
Student, verbatim: "(Also, add this conversation to my plans in agents, as this usage of AI helped me develop my island strucutre)". This record was created in answer.
