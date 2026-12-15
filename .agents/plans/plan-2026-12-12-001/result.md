# Result: roadmap for a fake Admiralty

AI tool: Claude (Claude Opus 5.5). No code was generated or changed.

## Changes made
Only the agent record under `.agents/plans/plan-2026-12-12-001/`.

## Validation performed
Read, on branch `feat/clions-fake-admiralty`:
- `crates/admiralty`: `Cargo.toml` (depends on `messages`, `views`, `geometry`, `shared`, `clues`, `ship_trait`; `clions-ship` as dev-dependency), `lib.rs`, `ship_positions.rs` (`KeyedSource` over `[Option<Cell>; 6]`), `test_map.rs` (empty).
- `crates/ship/src/clions_ship.rs`: implements `ShipTrait<DefaultMap>`; expects `Welcome` first, answers each `RoundOpen` with a `Submit` (currently always `Hold`), reads `RoundResult` events, stops on `GameOver` or on any non-`Success` receive.
- Common Code at `db59aa3`: `generate_all_channel_managers::<T>(capacity)` returns the Admiralty manager, one `ShipChannelManager` per `ShipId::ALL`, and the Cartographer manager; `AdmiraltyMessageManager::receive_from_ship` already waits until the deadline of the last `RoundOpen` sent to that ship and discards submissions for other rounds; `TurnToken::new(nonce)`; `RoundResult` carries `rejected: Option<Rejection>` (the protocol text still shows a separate `Rejected` message: the code is what compiles); no `Chart` trait exists in the Common Code.
- Protocol (local clone of `AP-archipelago-protocol` at `ebb59ef`): sections 7 (exchange, order of business, modes, conflicts), 8 (Chart interface and what the Admiralty may rely on), 9 (letters), 11 (rejections), 13 (open WG decisions), WG choices (crossbeam channels, threads, no async).

## Questions and answers

### Q1. Draft the steps to develop a fake Admiralty that leads to the real one
A. Key idea: the Admiralty "knows no rules of its own" (protocol 1); it only runs rounds, calls the Chart, and relays mail. So build the real Admiralty loop from the start, and make only the Chart fake. Later the real Chart replaces the fake one and the loop stays.
Steps:
1. Define the boundary: a `Chart` trait in the team's repo, copied from protocol 8 (`validate`, `apply`, `advance_round`, `view_for`, `spectator_view`, `outcome`, `params`, `map`, `weather_seed`, `round`, associated `ValidatedAction`). Agree with the team where it lives, since the real Chart will implement it.
2. Harness: build the Chart, call `generate_all_channel_managers::<DefaultMap>`, spawn one thread per Ship (`ShipTrait::new(channels).run()`), keep the Admiralty manager on the main thread, join the threads at the end.
3. Start of game: one `Welcome` per Ship (id, roster, params, map clone, weather seed), always the first message.
4. Round loop (Simultaneous, the six steps of protocol 7.2): `RoundOpen` with `view_for` and a fresh `TurnToken`; collect with `receive_from_ship` (timeout or wrong token means `Hold`); validate and immediately apply each submission in a fixed order (ascending `ShipId` until the WG fixes the order); check and relay letters (3 per submission, 4 clues, 256 characters; stamp `from`); `advance_round`; one `RoundResult` per Ship with its events (filtered by `Report::to`), inbox and rejection; optionally the state to the Cartographer.
5. End of game: a sunk Ship receives `GameOver { reason: Sunk }` as it sinks; when `outcome()` is `Some`, every Ship still afloat receives exactly one `GameOver`; nothing is sent afterwards.
6. Fake Chart, grown in steps: positions on the corners plus `Hold`, then `Move` (neighbour, water, free cell), then round cap and `Outcome::RoundCap`, then `Moor`/`AskClue` with real Islands (e.g. `ClionsIsland03`), then bombard and sinking if the Ship needs them. Everything not implemented is rejected with a `Rejection`, never a panic.
7. Test ships: a scripted Ship (plays a fixed list of actions and records what it receives) and misbehaving Ships (late, wrong token, wrong round, too much mail, dead thread) test the Admiralty; then `ClionsShip` runs against it.
8. Milestones: one Ship, `Welcome` + `GameOver` only (the thread stops); N rounds of `Hold`; `Move`; rejections and timeouts; letters; Islands; six Ships.
9. Towards the real Admiralty: swap the Chart, add Sequential mode, the WG's submission order and conflict rules, the Cartographer controls, configurable deadline and capacity, logging.
Open questions: who writes the real Chart and where the `Chart` trait lives; whether the WG will publish a `Chart` trait in the Common Code; the submission order; deadline behaviour at the exact instant; what to do when a Ship's channel is full.

### Q2. Should the map-type defect be reported with a pull request on the protocol repository?
Validation:
- Protocol repo README: corrections go through issues or pull requests, discussed in class; each must address exactly one problem, have a self-explanatory title, and a PR must be linked to the issue it solves. The protocol's preface asks to report defects to the WG and to fix them in the document.
- Public issue and PR lists of `AP-archipelago-protocol` and `Common_Code-AP_2026` (searched for "map" and "chart" on 2026-12-12; titles only): no item about the `map()` return type. Related but different: protocol #113 / PR #126 (Map made a trait), #114 / PR #115 and PR #134 (Chart made a trait, extended).
- Common Code `origin/main` (`46f6732`, 31 commits after the pinned `db59aa3`): `src/conformance/src/chart/chart_trait.rs` now defines the shared `Chart` trait with the same `fn map(&self) -> &impl Map;`.
- Scratch crate, case D: an impl may return `&DefaultMap` from `map()` (refining the trait, with `#[allow(refining_impl_trait)]`), and a harness written for that concrete chart type compiles; a harness generic over `C: Chart` still fails (E0308: expected `DefaultMap`, found `&impl Map`).
A. Yes, report it: the defect is now in the shared code every group implements, not only in the text. Suggested route, following the README: (1) one issue in the protocol repository, titled with section and problem (e.g. "8: `Chart::map` returns `&impl Map`, so a generic Admiralty cannot build `Welcome`"), with the three compiler results and the proposed associated type; (2) a pull request on section 8 linked to that issue, if the student wants to propose the fix; (3) a short issue in the Common Code pointing to it, since `conformance::Chart` would have to follow. Precision for the issue: a concrete chart type can work around it by refining `map()`, so the problem is specifically code generic over `Chart` (an Admiralty that can swap the fake and the real Chart). The AI did not post anything; the student opens the issue under their own account.

### Q3. Is the defect worth reporting if it only affects the optional fake Admiralty?
Validation:
- Latest protocol (`AP-archipelago-protocol` `origin/main` `c4497bb`, 2026-12-10; the local clone was at 2026-12-01): still `fn map(&self) -> &impl Map;` (line 925). Its preface: the document holds "everything two components must agree on", including "the interface the Chart exposes to the Admiralty".
- Common Code `conformance` suite: `map::<C: Chart>()` only reads the map through `Map` methods, so it is not affected, and switching to an associated type would not break it.
- Scratch crate, case E: a team's own real Chart whose impl follows the trait literally (`fn map(&self) -> &impl Map`), used by an Admiralty written for that one concrete type (not generic), still cannot get an owned `DefaultMap` for `Welcome` (E0308: expected `DefaultMap`, found `&impl Map`). Only case D (the impl refines the return type to `&DefaultMap`, which rustc flags with the `refining_impl_trait` lint) works.
A. It is not only a fake-Admiralty problem. The real game hits it too: whoever writes the real Chart must know to refine `map()` in the impl, against the trait as written, or the real Admiralty cannot send `Welcome` even without generics. Code generic over `Chart` (the fake/real swap, or an Admiralty driving another group's Chart, if the Main document foresees that) cannot work at all. Worth reporting, but the issue draft should lead with the real-game case rather than the fake Admiralty.

### Q4. Re-verify the issue's evidence before posting
Validation: rebuilt every case against the real `conformance::Chart` of the Common Code `origin/main` (`46f6732`, 2026-12-12), in a temporary checkout and a scratch crate implementing the trait (unrelated methods `todo!()`):
- `Map` has no supertraits; `AdmiraltyToShip<T>` and `ShipTrait<T>` require `T: Map + Clone + PartialEq + Send`.
- Case 1 (impl `-> &impl Map`, concrete Admiralty): E0308 `expected DefaultMap, found &impl Map`.
- Case 2 (impl refined to `-> &DefaultMap`): builds; without `#[allow(refining_impl_trait)]` rustc warns "impl trait in impl method signature does not match trait method signature" (`refining_impl_trait` lint group).
- Case 3 (generic `C: Chart`, refined impl present): E0308 `expected DefaultMap, found &impl Map`.
- Case 4 (trait `-> &(impl Map + Clone + PartialEq + Send)`): cloning and `generate_all_channel_managers::<T>` compile; handing the channels to a `ShipTrait<DefaultMap>` ship fails with E0308 `expected ShipChannelManager<DefaultMap>, found ShipChannelManager<T>`.
- Bare `-> &impl Map`, generic: rustc warns "call to `.clone()` on a reference in this situation does nothing".
- Proposed fix applied to `chart_trait.rs` in the temporary checkout: the conformance crate (with tests, `--no-run`) and the whole Common Code workspace compile; a generic Admiralty `C: Chart<GameMap = DefaultMap>` builds a real `Welcome` with `chart.map().clone()` and hands the channels to the ship.
A. All evidence in the issue draft is accurate. One wording fix: case 2 should say it compiles, and that without the `allow` attribute rustc warns (`refining_impl_trait`), since the snippet shows the attribute.
