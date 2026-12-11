# Result: review of the berth handling in `ClionsIsland03`

AI tool: Claude (Claude Opus 5.5). No code was generated or changed.

## Changes made
Only the agent record under `.agents/plans/plan-2026-12-11-001/`.

## Validation performed
On branch `feat/clions-island-03`, with the student's uncommitted changes to `clions_island_03.rs`:
- `cargo build -p clions-islands`: builds; 2 warnings (fields never read: `Berth::moored_at`, `Berth::gave_clue_this_visit`, `clues`, `memory`, `clue_cooldown`; expected while `ask_clue` is a stub).
- `cargo clippy -p clions-islands`: fails, because `lib.rs` has `#![deny(clippy::pedantic)]`: `match_same_arms` in `berth_of` (the `Some(_)` and `None` arms both return `None`). Also warnings: manual `Iterator::find` in `largest_ok`, collapsible `if` in `build_clues`.
- `cargo test -p clions-islands`: 9 passed, 0 failed.
- `cargo fmt --all --check`: differences, all in `clions_island_03.rs`.
- The repository has no CI workflow; `ClionsIsland03` is used nowhere else in the project.

## Questions and answers

### Q1. Do the mooring functions look good, and should the change be committed?
A. The structure is good: one `Option<Berth>` for the single berth, per-ship `Progress` in a `BTreeMap` (deterministic, as the trait requires), `history` filled on each mooring, and `leave_berth` clearing the berth only for the ship that holds it. `can_moor` returns `NoBerth` when another ship is moored and `Refused` when the same ship asks again, and it has no side effects. `moor` re-checks `can_moor` and does nothing on a caller error, which matches "violating a precondition must not cause a panic". The doc comment now says "up to 5 clues", which matches `build_clues` (up to 4 weakened plus the original).
Points to fix:
1. Bug: `round_advance` is empty, so `self.round` stays 1 forever. Every entry in `history` and every `moored_at` would be round 1, and the cooldown in `ask_clue` would never expire. `round_advance` must store the round it receives; it belongs with this change because `moor` depends on it.
2. The clippy error in `berth_of` (two arms returning `None`) blocks `cargo clippy`; the whole method can be a single filter on `self.berth`.
3. The commented-out code between `moor` and `ask_clue` sets the cooldown when the ship leaves. Setting it in `ask_clue`, when the clue is given, is simpler and matches "the timer does not reset after leaving": the cooldown then runs from the moment of the clue, whether the ship stays or leaves, and `remaining_wait` is correct while the ship is still moored. Remove the commented block either way before committing.
4. `Berth::moored_at` duplicates the last entry of `history` for that ship; keep it only if `ask_clue` will use it.
Commit: yes, on the feature branch, as a work-in-progress step, after fixing point 1 and running `cargo fmt --all` (AGENTS.md requires it before committing). Suggested message: `feat(islands): add berth and mooring state for island 03`. The stubs (`ask_clue` always `NothingMore`, `has_more_to_offer` always `true`) break the contract together, which is acceptable on the feature branch but not for a merge into `main`.
