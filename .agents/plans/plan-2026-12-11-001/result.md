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

### Q2. Feedback on `ask_clue`
Design: refuse if the ship is not moored; `NothingMore` once every tier was received; `Refused` for a second ask in the same visit; `Wait(n)` while `cooldown_ends_at` is in the future; otherwise give `clues[received_clues]`, advance the counter, start the cooldown from the current round and mark the visit. `round_advance` now stores the round.
Validation: on a scratch copy of the crate (the student's file was not changed), the function as written fails with E0308 at `self.memory.insert(ship, progress)`; after removing that line it fails with E0499 (second `self.memory.entry(ship)` while `progress` still borrows the map); after reading `progress.cooldown_ends_at` instead, the crate builds with one warning (unneeded parentheses in `Respond((clue))`).
A. The order of checks and the cooldown arithmetic are right: a clue given at round `t` makes the next one available from round `t + clue_cooldown`, the timer keeps running while the ship is away, and each visit after the cooldown advances one tier, so a ship that keeps returning eventually gets the original, as the contract requires. Points:
1. `progress` is already a mutable reference into `memory`: changes through it are stored in place, so the final `insert` is unnecessary (and is the type error).
2. The wait computation must use `progress` instead of a second `entry` call (borrow error).
3. Indexing `self.clues[...]` cannot panic because of the `NothingMore` check above; `get` would make that obvious without relying on the order of the checks (AGENTS.md: no undocumented panics). Optional.
4. A ship that stays moored after its clue gets `Refused` forever, even after the cooldown, because the clue-per-visit flag stays set: it must leave and come back. This is the intended policy; `remaining_wait` and its doc comment should state what it reports in that case.
5. `entry(...).or_default()` creates a `Progress` for every asking ship, even on early returns; harmless, but `remaining_wait` and `has_more_to_offer` take `&self` and must treat a missing entry as "nothing received yet".
6. Design risk, not a bug: with a single berth and no way for the Island to evict, a ship that never leaves blocks every other ship. Worth mentioning in the island's documentation, or raising with the team or Working Group if they consider it a contract issue.
Minor: typo `waititng_time`, extra parentheses in `Respond((clue))`, run `cargo fmt --all`.

### Q3. Should the island handle a ship that stays moored after its clue (always `Refused`), or leave it to the ship?
Validation: the updated `ask_clue` builds, `cargo clippy` reports only the deliberate `manual_find` warning, tests pass (9/9). Checked `protocol (1).pdf` (the copy downloaded on 2026-12-11) for what a ship sees: the result of `AskClue` reaches the ship only as `Event::Answered { island, answer }`; `remaining_wait` and `has_more_to_offer` are not part of the `ShipView`.
A. Leave it to the ship, and document the policy. The island cannot evict a ship, and the alternatives are worse: answering `Wait(n)` to a ship that already got its clue this visit would be misleading, because waiting while moored never produces the next clue under this policy. `Refused` is the honest answer. The system does not deadlock: a ship that leaves and comes back too early gets `Wait(n)`, and if it then stays moored `n` rounds it receives the next clue (the flag is per visit). The one-clue-per-visit rule is also useful with a single berth, because it pushes ships to free it. State the rule in the island's doc comment so teammates writing the ship know it.
Protocol conflict found: section 8.2 of `protocol (1).pdf` says "If a Ship leaves an Island before completing its wait, its waiting progress is reset; mooring there again starts a new wait", and that "a moored Ship has waited one round more" each round. The `Island::leave_berth` doc in the Common Code at the pinned rev `940ae81` says instead "The Island's policy determines whether unfinished waiting progress carries over to a later visit". The island's rule "clue timer does NOT reset after leaving" is allowed by the Common Code but not by that protocol sentence. Not resolved here: the student should check which text is current and, if they disagree, report it to the Working Group, as the protocol asks.
