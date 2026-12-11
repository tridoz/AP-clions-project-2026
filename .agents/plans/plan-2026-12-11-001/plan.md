# Plan: review of the berth handling in `ClionsIsland03`

The student implemented the island's state (`Progress`, `Berth`, fields of `ClionsIsland03`) and the mooring methods (`can_moor`, `is_moored`, `moor`, `leave_berth`) in `crates/islands/src/clions_island_03.rs`. The AI reviews them against the `Island` contract and says whether the change is ready to commit. No code is generated; `ask_clue`, `remaining_wait`, `has_more_to_offer` and `ask_history` are still stubs and are reviewed only where the new state affects them.

1. Read the file and the `Island` trait in the Common Code.
2. Build, lint (`cargo clippy`, the crate denies `clippy::pedantic`), test and format-check the islands crate without changing any file.
3. Give feedback and a commit recommendation following AGENTS.md (formatting, conventional commits).
4. Record the substantive answers in `result.md`.
