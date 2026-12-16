use crossbeam_channel::Sender;

use crate::decision::Decision;
use crate::ship_memory::ShipMemory;
use crate::tracker::Tracker;

use clions_map::clions_map::ClionsMap;
use geometry::{Cell, Map, Terrain};
use shared::{IslandId, Params, Round, Seed, ShipId};
use views::{Event, Rejection, ShipView};

use crate::magi_system_2::magi_gui::window::MagiWindow;

use islandtrait::island::IslandResponse;

use crate::magi_system_2::action_evaluation::ActionEvaluation;
use crate::magi_system_2::balthasar::create_balthasar;
use crate::magi_system_2::candidate::{Candidate, Target};
use crate::magi_system_2::casper::create_casper;
use crate::magi_system_2::decision::{ActionType, FinalDecision};
use crate::magi_system_2::game_analysis::GameAnalysis;
use crate::magi_system_2::game_phase::GamePhase;
use crate::magi_system_2::game_plan::GamePlan;
use crate::magi_system_2::magi::Magi;
use crate::magi_system_2::magi_gui::snapshot::DecisionSnapshot;
use crate::magi_system_2::melchior::create_melchior;
use crate::magi_system_2::mooring_memory::{MooringFailureReason, MooringMemory};
use crate::magi_system_2::pathfinding::{PathfindingConfig, find_path_to_island};
use crate::magi_system_2::scoring::{ContextualValues, DetailedScoredCandidate, ScoredCandidate};

/// Coordinates the three MAGI agents and manages the ship's strategic decisions.
///
/// The controller maintains the individual MAGI configurations, the current
/// island visiting plan, and the information required to handle unsuccessful
/// mooring attempts.
///
/// At each decision cycle, it synchronizes the strategic plan with the current
/// game state, analyzes the available actions, evaluates candidates through
/// all three MAGI agents, and selects the action with the highest aggregated
/// score.
///
/// The controller can also publish decision snapshots to an optional GUI
/// monitor without blocking the simulation.
#[derive(Debug, Clone)]
pub struct Controller {
    /// MAGI agent configured with an aggressive personality.
    pub melchior: Magi,

    /// MAGI agent configured with a neutral and adaptive personality.
    pub balthasar: Magi,

    /// MAGI agent configured with a defensive personality.
    pub casper: Magi,

    /// Current strategic plan, including the island visiting order and phase.
    pub plan: GamePlan,

    /// Island and round associated with the most recent mooring attempt.
    ///
    /// This information is used to determine whether the attempt succeeded
    /// or failed after the simulation advances to a subsequent round.
    last_moor_attempt: Option<(IslandId, Round)>,

    /// Hull integrity recorded when the current island route was planned.
    ///
    /// A decrease in hull integrity can trigger route recalculation because
    /// the ship's remaining durability affects pathfinding.
    last_planned_hull: Option<u32>,

    /// Tracks unsuccessful mooring attempts and temporarily unavailable islands.
    mooring_memory: MooringMemory,

    /// Optional channel used to publish decision snapshots to the GUI.
    snapshot_sender: Option<Sender<DecisionSnapshot>>,
}

/// Contains the individual and aggregated evaluations produced by the MAGI.
///
/// Each agent has a list of regular scored candidates and a corresponding
/// list containing more detailed scoring information. The aggregated list
/// combines the scores of all three agents and is used to select the final
/// action.
#[derive(Debug, Clone)]
pub struct MagiEvaluation {
    /// Candidate scores calculated by Melchior.
    pub melchior: Vec<ScoredCandidate>,

    /// Candidate scores calculated by Balthasar.
    pub balthasar: Vec<ScoredCandidate>,

    /// Candidate scores calculated by Casper.
    pub casper: Vec<ScoredCandidate>,

    /// Detailed candidate evaluations produced by Melchior.
    pub melchior_detailed: Vec<DetailedScoredCandidate>,

    /// Detailed candidate evaluations produced by Balthasar.
    pub balthasar_detailed: Vec<DetailedScoredCandidate>,

    /// Detailed candidate evaluations produced by Casper.
    pub casper_detailed: Vec<DetailedScoredCandidate>,

    /// Final candidate scores obtained by averaging the three MAGI scores.
    ///
    /// Candidates are ordered from highest to lowest aggregated score.
    pub aggregated: Vec<ScoredCandidate>,
}

impl Controller {
    /// Creates a new controller with all three MAGI agents initialized.
    ///
    /// Each agent is constructed using its dedicated personality
    /// configuration. The strategic plan starts with an empty island order,
    /// while mooring-related tracking and GUI communication are initialized
    /// without any previous state.
    ///
    /// # Returns
    ///
    /// A new `Controller` ready to coordinate the MAGI agents.
    pub fn new() -> Self {
        Self {
            melchior: create_melchior(),
            balthasar: create_balthasar(),
            casper: create_casper(),
            plan: GamePlan::new(Vec::new()),

            last_moor_attempt: None,
            last_planned_hull: None,
            mooring_memory: MooringMemory::new(),

            snapshot_sender: None,
        }
    }

    // -------------------------------------------------------------------------
    // GUI MONITOR
    // -------------------------------------------------------------------------

    /// Connects the decision monitor to the controller.
    ///
    /// The supplied sender is stored and used to publish decision snapshots.
    /// Replacing the sender changes the destination of subsequent snapshots.
    ///
    /// # Arguments
    ///
    /// * `sender` - Channel sender connected to the GUI monitor.
    pub fn set_snapshot_sender(&mut self, sender: Sender<DecisionSnapshot>) {
        self.snapshot_sender = Some(sender);
    }

    /// Disconnects the decision monitor.
    ///
    /// After this method is called, snapshots are no longer published
    /// through the controller.
    pub fn clear_snapshot_sender(&mut self) {
        self.snapshot_sender = None;
    }

    /// Publishes a decision snapshot without blocking the simulation.
    ///
    /// The snapshot is sent using `try_send`, so the controller does not wait
    /// if the receiving side is busy or the channel cannot accept another
    /// message. The send result is intentionally ignored.
    ///
    /// If no GUI sender is configured, the snapshot is discarded.
    ///
    /// # Arguments
    ///
    /// * `snapshot` - Snapshot containing the current decision and MAGI
    ///   evaluation results.
    fn publish_snapshot(&self, snapshot: DecisionSnapshot) {
        if let Some(sender) = &self.snapshot_sender {
            let _ = sender.try_send(snapshot);
        }
    }

    // -------------------------------------------------------------------------
    // ISLAND PLANNING
    // -------------------------------------------------------------------------

    /// Initializes the island visiting order using pathfinding and 2-opt.
    ///
    /// The method does nothing if an island visiting order has already been
    /// established.
    ///
    /// Otherwise, it discovers the islands on the map by examining the
    /// hexagonal disc centered at the origin. Starting from the ship's current
    /// position, it repeatedly selects the reachable island with the lowest
    /// estimated travel cost.
    ///
    /// The estimated cost includes the path length and an additional penalty
    /// for each unit of rock damage. After selecting an island, the simulated
    /// position, hull integrity, and round are updated to estimate the state
    /// from which the next island will be approached.
    ///
    /// If no remaining island is reachable, all remaining islands are appended
    /// to the visiting order without further path-based selection.
    ///
    /// Finally, the generated order is optimized using the 2-opt algorithm.
    ///
    /// # Arguments
    ///
    /// * `map` - Map containing the islands and terrain information.
    /// * `memory` - Current ship memory, including position and hull integrity.
    /// * `params` - Game parameters used for pathfinding and terrain damage.
    /// * `weather_seed` - Seed used to reproduce weather conditions.
    /// * `round` - Current game round.
    fn initialize_plan(
        &mut self,
        map: &ClionsMap,
        memory: &ShipMemory,
        params: &Params,
        weather_seed: u64,
        round: Round,
    ) {
        if !self.plan.island_order.is_empty() {
            return;
        }

        let center = Cell { q: 0, r: 0 };
        let mut remaining_islands = Vec::new();

        // Discover unique island identifiers within the map's hexagonal disc.
        for cell in center.disc(map.radius()) {
            if let Some(Terrain::Island(island_id)) = map.terrain(cell) {
                if !remaining_islands.contains(&island_id) {
                    remaining_islands.push(island_id);
                }
            }
        }

        let mut island_order = Vec::with_capacity(remaining_islands.len());

        // Maintain a simulated state while constructing the initial route.
        let mut current_position = memory.position();
        let mut current_hull = memory.hull();
        let mut current_round = round;

        // Estimated number of rounds required to service each selected island.
        const ISLAND_SERVICE_ROUNDS: u32 = 3;

        while !remaining_islands.is_empty() {
            let config = PathfindingConfig {
                weather_seed,
                round: current_round,
                hull: current_hull,
                hull_strength: params.hull_strength,
            };

            let mut best_index = None;
            let mut best_cost = u32::MAX;
            let mut best_path = None;

            // Find the reachable island with the lowest estimated travel cost.
            for (index, island) in remaining_islands.iter().enumerate() {
                let Some(path) = find_path_to_island(map, current_position, *island, &config) else {
                    continue;
                };

                // Count the damage expected from rock cells along the path.
                let rock_damage: u32 = path
                    .iter()
                    .filter(|step| matches!(map.terrain(step.next_cell), Some(Terrain::Rock)))
                    .map(|_| params.rock_damage())
                    .sum();

                // Rock damage receives twice the weight of an additional
                // movement step in the estimated route cost.
                let cost = (path.len() as u32).saturating_add(rock_damage.saturating_mul(2));

                if cost < best_cost {
                    best_cost = cost;
                    best_index = Some(index);
                    best_path = Some(path);
                }
            }

            // If no remaining island is reachable, preserve the remaining
            // identifiers by appending them to the visiting order.
            let Some(index) = best_index else {
                island_order.extend(remaining_islands);
                break;
            };

            let island = remaining_islands.remove(index);
            let path = best_path.unwrap();

            // Advance the simulated position to the end of the selected path.
            if let Some(last_step) = path.last() {
                current_position = last_step.next_cell;
            }

            // Account for rock damage along the selected path.
            for step in &path {
                if matches!(map.terrain(step.next_cell), Some(Terrain::Rock)) {
                    current_hull = current_hull.saturating_sub(params.rock_damage());
                }
            }

            // Advance the simulated round by the travel time and island service
            // duration before planning the next destination.
            current_round = current_round
                .saturating_add(path.len() as u32)
                .saturating_add(ISLAND_SERVICE_ROUNDS);

            island_order.push(island);
        }

        // Improve the greedy visiting order using 2-opt.
        let island_order = optimize_island_order(
            &island_order,
            map,
            memory.position(),
            memory.hull(),
            params,
            weather_seed,
            round,
        );

        self.plan = GamePlan::new(island_order);
        self.last_planned_hull = Some(memory.hull());
    }

    /// Determines whether the current island route should be recalculated.
    ///
    /// Replanning is required when the ship's current hull integrity is lower
    /// than the value recorded when the route was last planned.
    ///
    /// # Arguments
    ///
    /// * `memory` - Current ship memory containing the latest hull integrity.
    ///
    /// # Returns
    ///
    /// `true` if a previous hull value exists and the current hull integrity
    /// has decreased; otherwise, `false`.
    fn should_replan(&self, memory: &ShipMemory) -> bool {
        self.last_planned_hull.is_some_and(|previous| memory.hull() < previous)
    }

    /// Recalculates the visiting order of the remaining islands.
    ///
    /// Islands already visited by the ship are excluded. The remaining
    /// destinations are reordered using the current position, hull integrity,
    /// weather conditions, and round.
    ///
    /// Replanning is skipped while the controller is in a phase associated
    /// with an ongoing island visit, treasure search, or declaration.
    ///
    /// After recalculation, the current island is cleared, the phase is set
    /// to `NextIsland`, and previously stored paths are removed.
    ///
    /// # Arguments
    ///
    /// * `memory` - Current ship memory.
    /// * `map` - Current game map.
    /// * `params` - Game parameters used for pathfinding.
    /// * `weather_seed` - Seed used to reproduce weather conditions.
    /// * `round` - Current game round.
    fn replan_islands(
        &mut self,
        memory: &ShipMemory,
        map: &ClionsMap,
        params: &Params,
        weather_seed: u64,
        round: Round,
    ) {
        if matches!(
            self.plan.phase,
            GamePhase::Moor
                | GamePhase::AskUntilDone
                | GamePhase::GoToTreasure
                | GamePhase::Declare
                | GamePhase::WaitForIsland
        ) {
            return;
        }

        let remaining: Vec<IslandId> = self
            .plan
            .island_order
            .iter()
            .copied()
            .filter(|island| !memory.visited_islands().contains(island))
            .collect();

        let optimized = optimize_island_order(
            &remaining,
            map,
            memory.position(),
            memory.hull(),
            params,
            weather_seed,
            round,
        );

        self.plan.island_order = optimized;
        self.plan.current_island = None;
        self.plan.phase = GamePhase::NextIsland;
        self.plan.clear_paths();

        self.last_planned_hull = Some(memory.hull());
    }

    // -------------------------------------------------------------------------
    // EVALUATION
    // -------------------------------------------------------------------------

    /// Evaluates all three MAGI and returns their aggregated candidate scores.
    ///
    /// This is a convenience method that extracts the aggregated results
    /// from the more detailed evaluation.
    ///
    /// # Arguments
    ///
    /// * `analysis` - Current game analysis containing legal candidates.
    /// * `contexts` - Shared contextual evaluations for the candidates.
    ///
    /// # Returns
    ///
    /// Candidate scores aggregated across all three MAGI, sorted from highest
    /// to lowest.
    pub fn evaluate(
        &self,
        analysis: &GameAnalysis,
        contexts: &[(Candidate, ContextualValues)],
    ) -> Vec<ScoredCandidate> {
        self.evaluate_detailed(analysis, contexts).aggregated
    }

    /// Returns the highest-scoring candidate across all three MAGI.
    ///
    /// # Arguments
    ///
    /// * `analysis` - Current game analysis.
    /// * `contexts` - Shared contextual evaluations for the candidates.
    ///
    /// # Returns
    ///
    /// The first candidate in the aggregated score ordering, or `None`
    /// if no candidate is available.
    pub fn best_candidate(
        &self,
        analysis: &GameAnalysis,
        contexts: &[(Candidate, ContextualValues)],
    ) -> Option<ScoredCandidate> {
        self.evaluate(analysis, contexts).into_iter().next()
    }

    /// Converts the highest-scoring aggregated candidate into a final decision.
    ///
    /// The method evaluates all three MAGI, selects the first aggregated
    /// candidate, and copies its action and target into a `FinalDecision`.
    ///
    /// # Arguments
    ///
    /// * `analysis` - Current game analysis.
    /// * `contexts` - Shared contextual evaluations for the candidates.
    ///
    /// # Returns
    ///
    /// The final decision associated with the highest aggregated score,
    /// or `None` if the aggregated candidate list is empty.
    pub fn decide(&self, analysis: &GameAnalysis, contexts: &[(Candidate, ContextualValues)]) -> Option<FinalDecision> {
        let evaluation = self.evaluate_detailed(analysis, contexts);

        let best = evaluation.aggregated.first()?;

        Some(FinalDecision {
            action: best.candidate.action,
            target: best.candidate.target.clone(),
        })
    }

    /// Evaluates candidates independently through all three MAGI and aggregates their scores.
    ///
    /// Each MAGI receives the same game analysis and contextual values,
    /// but applies its own personality configuration and action-specific
    /// weights.
    ///
    /// The detailed results are converted into regular `ScoredCandidate`
    /// values for each agent. For every legal candidate, the three scores
    /// are then retrieved and averaged.
    ///
    /// Candidates are sorted in descending order according to their
    /// aggregated score.
    ///
    /// # Arguments
    ///
    /// * `analysis` - Current game analysis containing the legal candidates.
    /// * `contexts` - Shared contextual evaluations associated with candidates.
    ///
    /// # Returns
    ///
    /// A `MagiEvaluation` containing the individual and detailed results
    /// for each agent, together with the aggregated candidate scores.
    pub fn evaluate_detailed(
        &self,
        analysis: &GameAnalysis,
        contexts: &[(Candidate, ContextualValues)],
    ) -> MagiEvaluation {
        let melchior_detailed = self.melchior.evaluate_detailed(analysis, contexts);

        let balthasar_detailed = self.balthasar.evaluate_detailed(analysis, contexts);

        let casper_detailed = self.casper.evaluate_detailed(analysis, contexts);

        // Derive the regular scores from the detailed evaluations.
        let melchior: Vec<ScoredCandidate> = melchior_detailed
            .iter()
            .map(|result| ScoredCandidate::new(result.candidate.clone(), result.score.score))
            .collect();

        let balthasar: Vec<ScoredCandidate> = balthasar_detailed
            .iter()
            .map(|result| ScoredCandidate::new(result.candidate.clone(), result.score.score))
            .collect();

        let casper: Vec<ScoredCandidate> = casper_detailed
            .iter()
            .map(|result| ScoredCandidate::new(result.candidate.clone(), result.score.score))
            .collect();

        // Aggregate the three MAGI scores.
        let mut aggregated = Vec::with_capacity(analysis.legal_candidates.len());

        for candidate in &analysis.legal_candidates {
            let melchior_score = Self::find_score(candidate, &melchior);

            let balthasar_score = Self::find_score(candidate, &balthasar);

            let casper_score = Self::find_score(candidate, &casper);

            // All three agents contribute equally to the final score.
            let average_score = (melchior_score + balthasar_score + casper_score) / 3.0;

            aggregated.push(ScoredCandidate::new(candidate.clone(), average_score));
        }

        aggregated.sort_by(|a, b| b.score.total_cmp(&a.score));

        MagiEvaluation {
            melchior,
            balthasar,
            casper,

            melchior_detailed,
            balthasar_detailed,
            casper_detailed,

            aggregated,
        }
    }

    /// Retrieves the score associated with a specific candidate.
    ///
    /// Candidate matching is performed using the action type and target.
    /// Non-finite scores are discarded and treated as zero.
    ///
    /// # Arguments
    ///
    /// * `candidate` - Candidate whose score is requested.
    /// * `results` - Scored candidates produced by one MAGI agent.
    ///
    /// # Returns
    ///
    /// The matching finite score, or `0.0` if no valid score is found.
    fn find_score(candidate: &Candidate, results: &[ScoredCandidate]) -> f64 {
        results
            .iter()
            .find(|result| Self::same_candidate(candidate, &result.candidate))
            .map(|result| result.score)
            .filter(|score| score.is_finite())
            .unwrap_or(0.0)
    }

    /// Checks whether two candidates represent the same action and target.
    ///
    /// Two candidates are considered equal for aggregation purposes when
    /// both their action types and targets match.
    ///
    /// # Arguments
    ///
    /// * `first` - First candidate to compare.
    /// * `second` - Second candidate to compare.
    ///
    /// # Returns
    ///
    /// `true` if both candidates have the same action and target.
    fn same_candidate(first: &Candidate, second: &Candidate) -> bool {
        first.action == second.action && first.target == second.target
    }

    // -------------------------------------------------------------------------
    // MAIN DECISION
    // -------------------------------------------------------------------------

    /// Computes and returns the optimal action for the controlled ship.
    ///
    /// This method coordinates the complete decision-making cycle:
    ///
    /// 1. Initializes the island visiting plan if necessary.
    /// 2. Resolves any pending mooring attempt.
    /// 3. Synchronizes the plan with the latest ship and tracker information.
    /// 4. Recalculates the route if hull damage requires replanning.
    /// 5. Builds the current game analysis and filters unavailable mooring
    ///    destinations.
    /// 6. Updates the path towards the selected island and, when possible,
    ///    restricts movement candidates to the next cell on that path.
    /// 7. Calculates shared contextual values and evaluates all three MAGI.
    /// 8. Selects the highest-scoring candidate and publishes a GUI snapshot.
    ///
    /// If no aggregated candidate is available, the method returns
    /// `Decision::Hold`.
    ///
    /// A selected mooring action is recorded together with the current round
    /// so that its outcome can be resolved during a subsequent decision cycle
    /// or through an event.
    ///
    /// # Arguments
    ///
    /// * `memory` - Current ship memory, including position, hull integrity,
    ///   visited islands, and mooring information.
    /// * `tracker` - Tracker containing information accumulated during the game,
    ///   including the known treasure location.
    /// * `view` - Current ship view used to build the game analysis.
    /// * `params` - Game parameters.
    /// * `map` - Current game map.
    /// * `ship_id` - Identifier of the controlled ship.
    /// * `weather_seed` - Seed used to reproduce weather conditions.
    /// * `round` - Current game round.
    ///
    /// # Returns
    ///
    /// The selected `Decision`, or `Decision::Hold` if no candidate is available.
    pub fn get_optimal_move(
        &mut self,
        memory: &ShipMemory,
        tracker: &Tracker,
        view: &ShipView,
        params: &Params,
        map: &ClionsMap,
        ship_id: ShipId,
        weather_seed: Seed,
        round: Round,
    ) -> Decision {
        self.initialize_plan(map, memory, params, weather_seed, round);

        self.resolve_pending_moor(memory, map, params, weather_seed, round);

        self.synchronize_plan(memory, tracker, round);

        if self.should_replan(memory) {
            self.replan_islands(memory, map, params, weather_seed, round);

            self.synchronize_plan(memory, tracker, round);
        }

        // Indicate whether the ship has completed its visit to the moored island.
        let island_visit_completed = memory
            .moored_island()
            .is_some_and(|island| memory.visited_islands().contains(&island));

        let mut analysis = GameAnalysis::build(
            map,
            view,
            ship_id,
            tracker,
            params,
            weather_seed,
            round,
            island_visit_completed,
        );

        // Exclude islands where mooring should currently be avoided.
        analysis
            .legal_candidates
            .retain(|candidate| match (candidate.action, &candidate.target) {
                (ActionType::Moor, Some(Target::Island(island))) => !self.mooring_memory.should_avoid(*island, round),
                _ => true,
            });

        // Update the A* route before evaluating movement actions.
        self.update_island_path(memory, map, params, weather_seed, round);

        // Prefer the first step of the calculated route.
        if let Some(next_cell) = self.plan.next_cell() {
            let route_step_is_legal = analysis.legal_candidates.iter().any(|candidate| {
                candidate.action == ActionType::Move && candidate.target == Some(Target::Cell(next_cell))
            });

            if route_step_is_legal {
                analysis.legal_candidates.retain(|candidate| {
                    candidate.action != ActionType::Move || candidate.target == Some(Target::Cell(next_cell))
                });
            }
        }

        // Calculate the objective contextual values shared by all three agents.
        let contexts = ActionEvaluation::evaluate(
            &analysis,
            &self.plan,
            memory.position(),
            memory.hull(),
            params,
            map,
            weather_seed,
            round,
        );

        let evaluation = self.evaluate_detailed(&analysis, &contexts);

        let Some(best) = evaluation.aggregated.first() else {
            return Decision::Hold;
        };

        let final_decision = FinalDecision {
            action: best.candidate.action,
            target: best.candidate.target.clone(),
        };

        // Create the snapshot before converting the decision.
        // The evaluation is moved into the snapshot, not recalculated.
        let snapshot = DecisionSnapshot {
            round,
            position: memory.position(),
            hull: memory.hull(),
            phase: self.plan.phase,
            current_island: self.plan.current_island,
            decision: final_decision.clone(),
            evaluation,
        };

        self.publish_snapshot(snapshot);

        let decision = Self::to_decision(final_decision);

        // Record the selected island and round to resolve the mooring outcome later.
        if let Decision::Moor(island) = &decision {
            self.last_moor_attempt = Some((*island, round));
        }

        decision
    }

    // -------------------------------------------------------------------------
    // PATHFINDING
    // -------------------------------------------------------------------------

    /// Recalculates the path towards the currently selected island.
    ///
    /// Path calculation is performed only during the `GoToIsland` phase.
    /// If the controller is in another phase, or no current island is selected,
    /// the stored current path is cleared.
    ///
    /// The A* configuration uses the ship's current position and hull integrity,
    /// together with the current round and weather seed.
    ///
    /// If no path is found, an empty path is stored.
    ///
    /// # Arguments
    ///
    /// * `memory` - Current ship memory.
    /// * `map` - Current game map.
    /// * `params` - Game parameters used by pathfinding.
    /// * `weather_seed` - Seed used to reproduce weather conditions.
    /// * `round` - Current game round.
    fn update_island_path(
        &mut self,
        memory: &ShipMemory,
        map: &ClionsMap,
        params: &Params,
        weather_seed: u64,
        round: Round,
    ) {
        if self.plan.phase != GamePhase::GoToIsland {
            self.plan.set_current_path(Vec::new());
            return;
        }

        let Some(island) = self.plan.current_island else {
            self.plan.set_current_path(Vec::new());
            return;
        };

        let config = PathfindingConfig {
            weather_seed,
            round,
            hull: memory.hull(),
            hull_strength: params.hull_strength,
        };

        let path = find_path_to_island(map, memory.position(), island, &config).unwrap_or_default();

        self.plan.set_current_path(path);
    }

    // -------------------------------------------------------------------------
    // ISLAND AVAILABILITY
    // -------------------------------------------------------------------------

    /// Returns the islands whose mooring failures are still active.
    ///
    /// The method retrieves the failure records stored in `MooringMemory`,
    /// filters them according to the supplied round, and collects the
    /// identifiers of the corresponding islands.
    ///
    /// # Arguments
    ///
    /// * `round` - Current game round used to determine whether a failure
    ///   is still active.
    ///
    /// # Returns
    ///
    /// A vector containing the identifiers of temporarily unavailable islands.
    fn unavailable_islands(&self, round: Round) -> Vec<IslandId> {
        self.mooring_memory
            .failures()
            .iter()
            .filter(|failure| failure.is_active(round))
            .map(|failure| failure.island)
            .collect()
    }

    // -------------------------------------------------------------------------
    // DECISION CONVERSION
    // -------------------------------------------------------------------------

    /// Converts an internal final decision into the ship's public decision type.
    ///
    /// The action and target combination determines the corresponding
    /// `Decision` variant. Actions that do not require a specific target
    /// ignore the target value.
    ///
    /// If the action and target combination is not recognized, the method
    /// falls back to `Decision::Hold`.
    ///
    /// # Arguments
    ///
    /// * `decision` - Final decision produced by the MAGI evaluation.
    ///
    /// # Returns
    ///
    /// The corresponding ship `Decision`.
    fn to_decision(decision: FinalDecision) -> Decision {
        match (decision.action, decision.target) {
            (ActionType::Move, Some(Target::Cell(cell))) => Decision::Move(cell),

            (ActionType::Moor, Some(Target::Island(island))) => Decision::Moor(island),

            (ActionType::AskClue, _) => Decision::AskClue,

            (ActionType::Bombard, Some(Target::Ship(ship))) => Decision::Bombard(ship),

            (ActionType::Declare, _) => Decision::Declare,

            (ActionType::Hold, _) => Decision::Hold,

            _ => Decision::Hold,
        }
    }

    // -------------------------------------------------------------------------
    // EVENTS
    // -------------------------------------------------------------------------

    /// Processes events received after a simulation round.
    ///
    /// Mooring success clears the pending attempt, records the successful
    /// island in `MooringMemory`, and updates the strategic plan.
    ///
    /// An answer indicating that an island has no more information to provide
    /// marks the island visit as completed in the strategic plan.
    /// Other events are ignored by this method.
    ///
    /// # Arguments
    ///
    /// * `events` - Events generated during the simulation.
    pub fn on_events(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Moored { island } => {
                    self.last_moor_attempt = None;
                    self.mooring_memory.record_success(*island);
                    self.plan.on_moored(*island);
                }

                Event::Answered {
                    island,
                    answer: IslandResponse::NothingMore,
                } => {
                    self.plan.on_island_completed(*island);
                }

                _ => {}
            }
        }
    }

    // -------------------------------------------------------------------------
    // PLAN SYNCHRONIZATION
    // -------------------------------------------------------------------------

    /// Synchronizes the strategic plan with the current ship and tracker state.
    ///
    /// If the treasure location is known, the controller switches to treasure
    /// search. When the ship is already at the known treasure position, the
    /// phase is changed directly to `Declare`.
    ///
    /// An ongoing island visit in the `AskUntilDone` phase is not interrupted.
    ///
    /// Otherwise, the method determines whether a new island must be selected.
    /// This happens when the plan requests the next island, when the controller
    /// is waiting for an island, when no current island is selected, or when
    /// the current island has already been visited.
    ///
    /// If all islands have been visited, the controller starts the treasure
    /// search phase. Otherwise, it attempts to select the next available island,
    /// excluding islands whose mooring failures are still active.
    ///
    /// If no island can currently be selected, the current destination and
    /// stored paths are cleared. The resulting phase depends on whether
    /// a future availability round is known.
    ///
    /// # Arguments
    ///
    /// * `memory` - Current ship memory.
    /// * `tracker` - Tracker containing the known treasure location.
    /// * `round` - Current game round.
    fn synchronize_plan(&mut self, memory: &ShipMemory, tracker: &Tracker, round: Round) {
        // If the treasure location is known, prioritize it.
        if let Some(treasure) = tracker.treasure() {
            self.plan.start_treasure_search();

            if memory.position() == treasure {
                self.plan.phase = GamePhase::Declare;
            }

            return;
        }

        // Do not interrupt an ongoing island visit.
        if self.plan.phase == GamePhase::AskUntilDone {
            return;
        }

        let current_island_visited = self
            .plan
            .current_island
            .is_some_and(|island| memory.visited_islands().contains(&island));

        let must_select_next = self.plan.phase == GamePhase::NextIsland
            || self.plan.phase == GamePhase::WaitForIsland
            || self.plan.current_island.is_none()
            || current_island_visited;

        if !must_select_next {
            return;
        }

        let has_unvisited_islands = self
            .plan
            .island_order
            .iter()
            .any(|island| !memory.visited_islands().contains(island));

        // All islands have already been visited.
        if !has_unvisited_islands {
            self.plan.start_treasure_search();
            return;
        }

        // Temporarily unavailable islands are excluded.
        let unavailable = self.unavailable_islands(round);

        let selected = self
            .plan
            .select_next_available_island(memory.visited_islands(), &unavailable);

        if selected {
            return;
        }

        // No island is currently available.
        self.plan.current_island = None;
        self.plan.clear_paths();

        self.plan.phase = if self.mooring_memory.next_available_round(round).is_some() {
            GamePhase::WaitForIsland
        } else {
            GamePhase::NextIsland
        };
    }

    // -------------------------------------------------------------------------
    // MOORING
    // -------------------------------------------------------------------------

    /// Resolves a pending mooring attempt after the simulation advances.
    ///
    /// An attempt is resolved only when the current round is greater than
    /// the round in which it was recorded.
    ///
    /// If the ship's memory indicates that it is moored to the attempted
    /// island, the attempt is considered successful and the corresponding
    /// mooring memory is updated.
    ///
    /// Otherwise, the attempt is recorded as an unknown failure. The island
    /// is deferred in the strategic plan, and the remaining unvisited islands
    /// are reordered. The failed island is then appended to the end of the
    /// resulting order.
    ///
    /// # Arguments
    ///
    /// * `memory` - Current ship memory used to determine whether mooring
    ///   succeeded.
    /// * `map` - Current game map.
    /// * `params` - Game parameters used for route optimization.
    /// * `weather_seed` - Seed used to reproduce weather conditions.
    /// * `round` - Current game round.
    fn resolve_pending_moor(
        &mut self,
        memory: &ShipMemory,
        map: &ClionsMap,
        params: &Params,
        weather_seed: u64,
        round: Round,
    ) {
        let Some((island, attempted_round)) = self.last_moor_attempt else {
            return;
        };

        if round <= attempted_round {
            return;
        }

        // Mooring succeeded.
        if memory.moored_island() == Some(island) {
            self.last_moor_attempt = None;
            self.mooring_memory.record_success(island);
            return;
        }

        self.last_moor_attempt = None;

        self.mooring_memory
            .record_failure(island, attempted_round, MooringFailureReason::Unknown);

        self.plan.defer_island(island);

        // Keep only unvisited islands other than the failed destination.
        let mut remaining: Vec<IslandId> = self
            .plan
            .island_order
            .iter()
            .copied()
            .filter(|id| *id != island && !memory.visited_islands().contains(id))
            .collect();

        // Reorder the remaining destinations from the ship's current state.
        remaining = optimize_island_order(
            &remaining,
            map,
            memory.position(),
            memory.hull(),
            params,
            weather_seed,
            round,
        );

        // Defer the failed island until the other remaining islands have
        // been considered.
        remaining.push(island);

        self.plan.island_order = remaining;
        self.plan.current_island = None;
        self.plan.phase = GamePhase::NextIsland;
        self.plan.clear_paths();

        self.last_planned_hull = Some(memory.hull());
    }

    /// Handles a rejection received after a mooring attempt.
    ///
    /// The rejection is interpreted only when a pending mooring attempt exists.
    /// `NoBerth` and `IslandRefused` are recorded as specific mooring failure
    /// reasons.
    ///
    /// Other rejection types clear the pending attempt without modifying
    /// the mooring memory or strategic island order.
    ///
    /// For recognized mooring failures, the attempt is cleared and the
    /// strategic plan is reset to select another island. The current island
    /// order is preserved.
    ///
    /// # Arguments
    ///
    /// * `rejection` - Rejection received from the simulation.
    /// * `_round` - Current game round. This parameter is currently unused.
    /// * `_memory` - Current ship memory. This parameter is currently unused.
    pub fn on_rejection(&mut self, rejection: Rejection, _round: Round, _memory: &ShipMemory) {
        let Some((island, attempted_round)) = self.last_moor_attempt else {
            return;
        };

        let reason = match rejection {
            Rejection::NoBerth => MooringFailureReason::NoBerth,
            Rejection::IslandRefused => MooringFailureReason::IslandRefused,

            _ => {
                self.last_moor_attempt = None;
                return;
            }
        };

        self.mooring_memory.record_failure(island, attempted_round, reason);

        self.last_moor_attempt = None;

        // Keep the strategic island order unchanged.
        self.plan.current_island = None;
        self.plan.phase = GamePhase::NextIsland;
        self.plan.clear_paths();
    }

    // -------------------------------------------------------------------------
    // ACCESSORS
    // -------------------------------------------------------------------------

    /// Returns an immutable reference to the current strategic plan.
    ///
    /// # Returns
    ///
    /// A shared reference to the controller's `GamePlan`.
    pub fn plan(&self) -> &GamePlan {
        &self.plan
    }

    /// Returns a mutable reference to the current strategic plan.
    ///
    /// This allows the caller to inspect and modify the controller's plan.
    ///
    /// # Returns
    ///
    /// A mutable reference to the controller's `GamePlan`.
    pub fn plan_mut(&mut self) -> &mut GamePlan {
        &mut self.plan
    }

    /// Starts the MAGI decision monitor in a separate thread.
    ///
    /// A bounded channel with capacity one is created to transfer decision
    /// snapshots from the controller to the GUI. The sender is stored in
    /// the controller, while the receiver is moved into the GUI thread.
    ///
    /// The GUI window is initialized and run independently of the simulation.
    /// If window initialization or execution fails, the error is printed
    /// to standard error.
    pub fn enable_gui(&mut self) {
        let (sender, receiver) = crossbeam_channel::bounded(1);

        self.snapshot_sender = Some(sender);

        std::thread::spawn(move || {
            let window = MagiWindow::new(receiver);

            if let Err(error) = window.run() {
                eprintln!("[MAGI GUI] {error}");
            }
        });
    }
}

// -----------------------------------------------------------------------------
// ISLAND ORDER OPTIMIZATION
// -----------------------------------------------------------------------------

/// Calculates the estimated total cost of visiting islands in a given order.
///
/// The route is simulated sequentially, starting from the supplied position,
/// hull integrity, and round. For each island, A* calculates a path using
/// the current simulated state.
///
/// The cost includes the number of movement steps and twice the total expected
/// rock damage. After each path, the simulated position, hull integrity,
/// and round are updated before calculating the next route.
////
//// The simulation also accounts for a fixed island service duration of
//// three rounds between consecutive destinations.
///
/// # Arguments
///
/// * `order` - Ordered list of island identifiers to visit.
/// * `map` - Current game map.
/// * `start` - Initial ship position.
/// * `initial_hull` - Initial hull integrity.
/// * `params` - Game parameters used for pathfinding and terrain damage.
/// * `weather_seed` - Seed used to reproduce weather conditions.
/// * `initial_round` - Round from which route simulation begins.
///
/// # Returns
///
/// The estimated total route cost, or `None` if at least one island
/// cannot be reached.
fn calculate_order_cost(
    order: &[IslandId],
    map: &ClionsMap,
    start: Cell,
    initial_hull: u32,
    params: &Params,
    weather_seed: u64,
    initial_round: Round,
) -> Option<u64> {
    const ISLAND_SERVICE_ROUNDS: u32 = 3;

    let mut position = start;
    let mut hull = initial_hull;
    let mut round = initial_round;
    let mut total_cost = 0u64;

    for &island in order {
        let config = PathfindingConfig {
            weather_seed,
            round,
            hull,
            hull_strength: params.hull_strength,
        };

        let path = find_path_to_island(map, position, island, &config)?;

        let travel_rounds = path.len() as u32;
        let mut total_rock_damage = 0u32;

        // Update hull integrity and accumulate the damage caused by rock cells.
        for step in &path {
            if matches!(map.terrain(step.next_cell), Some(Terrain::Rock)) {
                let damage = params.rock_damage();

                hull = hull.saturating_sub(damage);

                total_rock_damage = total_rock_damage.saturating_add(damage);
            }
        }

        // Movement steps and rock damage contribute separately to the cost.
        total_cost += travel_rounds as u64;
        total_cost += (total_rock_damage as u64) * 2;

        // Continue the route from the destination reached by the current path.
        if let Some(last_step) = path.last() {
            position = last_step.next_cell;
        }

        // Account for travel time and the fixed service duration.
        round = round
            .saturating_add(travel_rounds)
            .saturating_add(ISLAND_SERVICE_ROUNDS);
    }

    Some(total_cost)
}

/// Improves an island visiting order using the 2-opt optimization algorithm.
///
/// The algorithm begins with the supplied order and evaluates alternative
/// routes obtained by reversing contiguous sections of the island sequence.
///
/// Each candidate route is evaluated using `calculate_order_cost`. A route
/// replaces the current best order only when its estimated cost is strictly
/// lower.
///
/// The search repeats until no further improvement can be found. Orders
/// containing fewer than three islands are returned unchanged.
////
//// If the initial route cannot be evaluated because at least one island
//// is unreachable, the original order is returned without optimization.
///
/// # Arguments
///
/// * `initial_order` - Initial sequence of island identifiers.
/// * `map` - Current game map.
/// * `start` - Initial ship position.
/// * `initial_hull` - Initial hull integrity.
/// * `params` - Game parameters used for route evaluation.
/// * `weather_seed` - Seed used to reproduce weather conditions.
/// * `initial_round` - Round from which route evaluation begins.
///
/// # Returns
///
/// An optimized island visiting order. If no improvement is found,
/// the returned order is identical to the initial order.
fn optimize_island_order(
    initial_order: &[IslandId],
    map: &ClionsMap,
    start: Cell,
    initial_hull: u32,
    params: &Params,
    weather_seed: u64,
    initial_round: Round,
) -> Vec<IslandId> {
    if initial_order.len() < 3 {
        return initial_order.to_vec();
    }

    let mut best_order = initial_order.to_vec();

    let Some(mut best_cost) = calculate_order_cost(
        &best_order,
        map,
        start,
        initial_hull,
        params,
        weather_seed,
        initial_round,
    ) else {
        return best_order;
    };

    loop {
        let mut improved_order = None;
        let mut improved_cost = best_cost;

        // Evaluate every contiguous section that can be reversed.
        for i in 0..best_order.len() - 1 {
            for j in (i + 1)..best_order.len() {
                let mut candidate = best_order.clone();

                candidate[i..=j].reverse();

                let Some(candidate_cost) = calculate_order_cost(
                    &candidate,
                    map,
                    start,
                    initial_hull,
                    params,
                    weather_seed,
                    initial_round,
                ) else {
                    continue;
                };

                // Retain the best improvement found during this iteration.
                if candidate_cost < improved_cost {
                    improved_cost = candidate_cost;
                    improved_order = Some(candidate);
                }
            }
        }

        let Some(new_order) = improved_order else {
            break;
        };

        best_order = new_order;
        best_cost = improved_cost;
    }

    best_order
}
