# Plan: roadmap for a fake Admiralty (crate `clions-admiralty`)

The student builds a fake Admiralty to test the team's Ship, designed so that it grows into the real Admiralty. The AI drafts the general steps; no code is generated.

1. Read what exists: `crates/admiralty` (skeleton, `ShipPositions`, empty `test_map.rs`), the Ship loop in `crates/ship/src/clions_ship.rs`, the Common Code at the pinned rev `db59aa3` (`messages`, `views`, `shiptrait`, `shared`), and the up-to-date protocol (`AP-archipelago-protocol/protocol.tex`, read only).
2. Draft the roadmap: the boundary between Admiralty and Chart, the harness, the round loop, the fake Chart, the test ships, the milestones, and what changes when the real Chart arrives.
3. List the open questions for the team and the Working Group.
4. Record the result in `result.md`.
