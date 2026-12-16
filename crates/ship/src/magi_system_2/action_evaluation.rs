use crate::magi_system_2::candidate::{Candidate, Target};
use crate::magi_system_2::decision::ActionType;
use crate::magi_system_2::game_analysis::{GameAnalysis, VisibleShip};
use crate::magi_system_2::game_phase::GamePhase;
use crate::magi_system_2::game_plan::GamePlan;
use crate::magi_system_2::pathfinding::{PathfindingConfig, find_path_to_any, find_path_to_island};
use crate::magi_system_2::results_personalities::PersonalityTrait;
use crate::magi_system_2::scoring::ContextualValues;

use geometry::{Cell, Map, Terrain};
use shared::{Params, Round};

/// Computes the objective contextual evaluation of every legal candidate.
///
/// Each candidate is evaluated using information about the current game state,
/// the ship's position and condition, the strategic plan, and the map.
///
/// The resulting contextual values describe how relevant each candidate is
/// to the different personality traits. These values are shared by all three
/// MAGI agents, which subsequently apply their own personality weights.
///
/// This structure does not maintain state; all evaluation methods are
/// associated functions.
pub struct ActionEvaluation;

impl ActionEvaluation {
    /// Evaluates every legal candidate using the current game state.
    ///
    /// Each candidate is cloned and paired with its corresponding contextual
    /// values. The original candidate collection is not modified.
    ///
    /// # Arguments
    ///
    /// * `analysis` - Current game analysis, including legal candidates,
    ///   visible ships, and possible treasure locations.
    /// * `plan` - Current strategic plan and navigation phase.
    /// * `own_position` - Current position of the controlled ship.
    /// * `own_hull` - Current hull integrity of the controlled ship.
    /// * `params` - Game parameters used for movement, damage, and combat.
    /// * `map` - Map providing terrain information and pathfinding data.
    /// * `weather_seed` - Seed used to reproduce weather conditions.
    /// * `round` - Current game round.
    ///
    /// # Returns
    ///
    /// A vector containing each legal candidate paired with its contextual
    /// evaluation.
    pub fn evaluate(
        analysis: &GameAnalysis,
        plan: &GamePlan,
        own_position: Cell,
        own_hull: u32,
        params: &Params,
        map: &impl Map,
        weather_seed: u64,
        round: Round,
    ) -> Vec<(Candidate, ContextualValues)> {
        analysis
            .legal_candidates
            .iter()
            .map(|candidate| {
                let context = Self::evaluate_candidate(
                    candidate,
                    analysis,
                    plan,
                    own_position,
                    own_hull,
                    params,
                    map,
                    weather_seed,
                    round,
                );

                (candidate.clone(), context)
            })
            .collect()
    }

    /// Evaluates a single candidate according to its action type.
    ///
    /// A default contextual evaluation is created first. The corresponding
    /// action-specific evaluator then updates the personality traits relevant
    /// to that action.
    ///
    /// # Arguments
    ///
    /// * `candidate` - Candidate action being evaluated.
    /// * `analysis` - Current game analysis.
    /// * `plan` - Current strategic plan.
    /// * `own_position` - Current position of the controlled ship.
    /// * `own_hull` - Current hull integrity.
    /// * `params` - Game parameters.
    /// * `map` - Current game map.
    /// * `weather_seed` - Seed used for weather calculations.
    /// * `round` - Current game round.
    ///
    /// # Returns
    ///
    /// The contextual values calculated for the candidate.
    fn evaluate_candidate(
        candidate: &Candidate,
        analysis: &GameAnalysis,
        plan: &GamePlan,
        own_position: Cell,
        own_hull: u32,
        params: &Params,
        map: &impl Map,
        weather_seed: u64,
        round: Round,
    ) -> ContextualValues {
        let mut context = Self::default_context();

        match candidate.action {
            ActionType::Move => {
                Self::evaluate_move(
                    &mut context,
                    candidate,
                    analysis,
                    plan,
                    own_position,
                    own_hull,
                    params,
                    map,
                    weather_seed,
                    round,
                );
            }

            ActionType::Moor => {
                Self::evaluate_moor(&mut context, candidate, plan);
            }

            ActionType::AskClue => {
                Self::evaluate_ask_clue(&mut context, plan);
            }

            ActionType::Bombard => {
                Self::evaluate_bombard(&mut context, candidate, analysis, own_position, own_hull, params);
            }

            ActionType::Declare => {
                Self::evaluate_declare(&mut context, analysis, plan, own_position);
            }

            ActionType::Hold => {
                Self::evaluate_hold(&mut context, analysis, own_position, own_hull, params);
            }
        }

        context
    }

    /// Creates a default contextual evaluation for all personality traits.
    ///
    /// Every trait initially receives a neutral value of `0.5`. The
    /// action-specific evaluation methods override these values as needed.
    ///
    /// # Returns
    ///
    /// A new `ContextualValues` instance with all personality traits
    /// initialized to `0.5`.
    fn default_context() -> ContextualValues {
        let mut context = ContextualValues::new();

        for trait_type in [
            PersonalityTrait::Aggression,
            PersonalityTrait::Defensiveness,
            PersonalityTrait::RiskTolerance,
            PersonalityTrait::ClueSeeking,
            PersonalityTrait::Exploration,
            PersonalityTrait::TerritorialControl,
            PersonalityTrait::Cooperation,
            PersonalityTrait::Opportunism,
            PersonalityTrait::Caution,
            PersonalityTrait::Adaptability,
        ] {
            context.set(trait_type, 0.5);
        }

        context
    }

    /// Evaluates a movement candidate according to strategic progress and risk.
    ///
    /// The evaluation considers:
    ///
    /// * Progress towards the current strategic objective.
    /// * Progress towards the possible treasure locations.
    /// * Changes in distance from visible enemy ships.
    /// * The danger represented by nearby enemies.
    ///
    /// The resulting values are assigned to the personality traits associated
    /// with exploration, aggression, defensiveness, risk tolerance, and
    /// opportunistic behaviour.
    ///
    /// If the candidate does not contain a cell destination, the contextual
    /// values remain unchanged.
    ///
    /// # Arguments
    ///
    /// * `context` - Mutable contextual evaluation being constructed.
    /// * `candidate` - Movement candidate being evaluated.
    /// * `analysis` - Current game analysis.
    /// * `plan` - Current strategic plan.
    /// * `own_position` - Current position of the controlled ship.
    /// * `own_hull` - Current hull integrity.
    /// * `params` - Game parameters.
    /// * `map` - Current game map.
    /// * `weather_seed` - Seed used for weather calculations.
    /// * `round` - Current game round.
    fn evaluate_move(
        context: &mut ContextualValues,
        candidate: &Candidate,
        analysis: &GameAnalysis,
        plan: &GamePlan,
        own_position: Cell,
        own_hull: u32,
        params: &Params,
        map: &impl Map,
        weather_seed: u64,
        round: Round,
    ) {
        let Some(Target::Cell(destination)) = candidate.target else {
            return;
        };

        // Calculate how much this move advances the current objective.
        let path_progress = Self::calculate_path_progress(
            destination,
            plan,
            analysis,
            own_position,
            own_hull,
            params,
            map,
            weather_seed,
            round,
        );

        // Evaluate progress towards possible treasure locations.
        let treasure_progress = Self::distance_progress(own_position, destination, &analysis.treasure_candidates);

        // Compare the nearest enemy distance before and after the movement.
        let enemy_distance_before = Self::nearest_enemy_distance(own_position, &analysis.visible_ships);

        let enemy_distance_after = Self::nearest_enemy_distance(destination, &analysis.visible_ships);

        // Assign a defensive value based on the change in enemy proximity.
        let defensive_value = match (enemy_distance_before, enemy_distance_after) {
            (Some(before), Some(after)) if after > before => 1.0,
            (Some(before), Some(after)) if after < before => 0.2,
            (Some(_), Some(_)) => 0.6,
            _ => 0.5,
        };

        let danger = Self::danger_level(enemy_distance_after, params.vision_range);

        context.set(PersonalityTrait::Aggression, 1.0 - danger);
        context.set(PersonalityTrait::Defensiveness, defensive_value);
        context.set(PersonalityTrait::RiskTolerance, 1.0 - danger);

        context.set(
            PersonalityTrait::Exploration,
            path_progress.max(treasure_progress * 0.8),
        );

        context.set(PersonalityTrait::ClueSeeking, path_progress);
        context.set(PersonalityTrait::TerritorialControl, path_progress);
        context.set(PersonalityTrait::Opportunism, treasure_progress);
        context.set(PersonalityTrait::Caution, defensive_value);
        context.set(PersonalityTrait::Adaptability, 1.0 - danger);
    }

    /// Measures progress towards the current strategic objective using A*.
    ///
    /// Two paths are calculated:
    ///
    /// * The current path, starting from the ship's present position.
    /// * The remaining path, starting from the candidate destination.
    ///
    /// The second calculation uses the next round and the hull integrity
    /// expected after entering the destination cell. This accounts for
    /// weather changes and potential damage caused by rock terrain.
    ///
    /// For island-related phases, the objective is the currently selected
    /// island. For treasure-related phases, the objective is the nearest
    /// reachable treasure candidate.
    ///
    /// Progress is normalized according to the difference between the two
    /// path lengths. A shorter remaining path produces a positive value,
    /// an unchanged path produces `0.5`, and a longer path produces `0.0`.
    ///
    /// # Arguments
    ///
    /// * `destination` - Cell reached by the candidate movement.
    /// * `plan` - Current strategic plan and navigation phase.
    /// * `analysis` - Current game analysis containing treasure candidates.
    /// * `own_position` - Current ship position.
    /// * `own_hull` - Current hull integrity.
    /// * `params` - Game parameters, including hull strength.
    /// * `map` - Current game map.
    /// * `weather_seed` - Seed used for weather calculations.
    /// * `round` - Current game round.
    ///
    /// # Returns
    ///
    /// A normalized progress value between `0.0` and `1.0`. Returns `0.5`
    /// when the current phase does not provide a specific objective, or when
    /// no target is available. Returns `0.0` when a required path cannot
    /// be found.
    fn calculate_path_progress(
        destination: Cell,
        plan: &GamePlan,
        analysis: &GameAnalysis,
        own_position: Cell,
        own_hull: u32,
        params: &Params,
        map: &impl Map,
        weather_seed: u64,
        round: Round,
    ) -> f64 {
        let (current_length, next_length) = match plan.phase {
            GamePhase::GoToIsland | GamePhase::Moor => {
                let Some(island) = plan.current_island else {
                    return 0.5;
                };

                let current_config = PathfindingConfig {
                    weather_seed,
                    round,
                    hull: own_hull,
                    hull_strength: params.hull_strength,
                };

                let destination_hull = Self::hull_after_move(destination, own_hull, map, params);

                let next_config = PathfindingConfig {
                    weather_seed,
                    round: round.saturating_add(1),
                    hull: destination_hull,
                    hull_strength: params.hull_strength,
                };

                let current_path = find_path_to_island(map, own_position, island, &current_config);

                let next_path = find_path_to_island(map, destination, island, &next_config);

                let (Some(current_path), Some(next_path)) = (current_path, next_path) else {
                    return 0.0;
                };

                (current_path.len(), next_path.len())
            }

            GamePhase::GoToTreasure | GamePhase::Declare => {
                if analysis.treasure_candidates.is_empty() {
                    return 0.5;
                }

                let current_config = PathfindingConfig {
                    weather_seed,
                    round,
                    hull: own_hull,
                    hull_strength: params.hull_strength,
                };

                let destination_hull = Self::hull_after_move(destination, own_hull, map, params);

                let next_config = PathfindingConfig {
                    weather_seed,
                    round: round.saturating_add(1),
                    hull: destination_hull,
                    hull_strength: params.hull_strength,
                };

                let current_path = find_path_to_any(map, own_position, &analysis.treasure_candidates, &current_config);

                let next_path = find_path_to_any(map, destination, &analysis.treasure_candidates, &next_config);

                let (Some(current_path), Some(next_path)) = (current_path, next_path) else {
                    return 0.0;
                };

                (current_path.len(), next_path.len())
            }

            _ => return 0.5,
        };

        if current_length == 0 {
            return 0.0;
        }

        if next_length < current_length {
            (current_length - next_length) as f64 / current_length as f64
        } else if next_length == current_length {
            0.5
        } else {
            0.0
        }
    }

    /// Calculates the hull integrity remaining after entering a destination cell.
    ///
    /// Rock terrain causes damage according to the configured rock damage
    /// value. Other terrain types leave the hull integrity unchanged.
    ///
    /// Saturating subtraction ensures that the resulting hull value cannot
    /// become negative.
    ///
    /// # Arguments
    ///
    /// * `destination` - Cell entered by the ship.
    /// * `hull` - Current hull integrity.
    /// * `map` - Current game map used to determine destination terrain.
    /// * `params` - Game parameters containing the rock damage value.
    ///
    /// # Returns
    ///
    /// The hull integrity expected after entering the destination cell.
    fn hull_after_move(destination: Cell, hull: u32, map: &impl Map, params: &Params) -> u32 {
        match map.terrain(destination) {
            Some(Terrain::Rock) => hull.saturating_sub(params.rock_damage()),
            _ => hull,
        }
    }

    /// Evaluates a mooring candidate according to the current strategic target.
    ///
    /// Mooring is generally associated with clue gathering, exploration,
    /// territorial control, opportunism, caution, and adaptability.
    ///
    /// If the candidate targets the island currently selected by the strategic
    /// plan, its opportunism value is increased. Otherwise, clue-seeking and
    /// opportunism receive lower values.
    ///
    /// # Arguments
    ///
    /// * `context` - Mutable contextual evaluation being constructed.
    /// * `candidate` - Mooring candidate being evaluated.
    /// * `plan` - Current strategic plan containing the selected island.
    fn evaluate_moor(context: &mut ContextualValues, candidate: &Candidate, plan: &GamePlan) {
        let targets_current_island = matches!(
            (&candidate.target, plan.current_island),
            (Some(Target::Island(target)), Some(current))
                if *target == current
        );

        context.set(PersonalityTrait::ClueSeeking, 1.0);
        context.set(PersonalityTrait::Exploration, 0.8);
        context.set(PersonalityTrait::TerritorialControl, 0.7);
        context.set(PersonalityTrait::Opportunism, 0.8);
        context.set(PersonalityTrait::Caution, 0.8);
        context.set(PersonalityTrait::Adaptability, 0.8);

        if targets_current_island {
            context.set(PersonalityTrait::Opportunism, 1.0);
        } else {
            context.set(PersonalityTrait::ClueSeeking, 0.4);
            context.set(PersonalityTrait::Opportunism, 0.4);
        }
    }

    /// Evaluates a candidate that requests a clue from the current island.
    ///
    /// Asking for a clue is considered most valuable during the
    /// `AskUntilDone` phase. Outside that phase, its clue-seeking value
    /// is reduced.
    ///
    /// The action also receives contextual values reflecting caution,
    /// adaptability, and opportunism.
    ///
    /// # Arguments
    ///
    /// * `context` - Mutable contextual evaluation being constructed.
    /// * `plan` - Current strategic plan used to determine the active phase.
    fn evaluate_ask_clue(context: &mut ContextualValues, plan: &GamePlan) {
        let correct_phase = plan.phase == GamePhase::AskUntilDone;

        context.set(PersonalityTrait::ClueSeeking, if correct_phase { 1.0 } else { 0.3 });

        context.set(PersonalityTrait::Exploration, 0.2);
        context.set(PersonalityTrait::Caution, 0.9);
        context.set(PersonalityTrait::Adaptability, 0.8);
        context.set(PersonalityTrait::Opportunism, 0.8);
    }

    /// Evaluates a bombardment candidate against a visible enemy ship.
    ///
    /// The evaluation considers the distance to the target, the available
    /// bombardment range, the controlled ship's remaining hull integrity,
    /// and the threat represented by the enemy's proximity.
    ///
    /// The opportunity value decreases as the target moves farther away
    /// from the controlled ship. Risk tolerance is based on the current
    /// hull ratio, while defensive and territorial values depend on the
    /// estimated enemy threat.
    ///
    /// If the candidate does not identify a ship target, or the target
    /// cannot be found among the visible ships, no values are modified.
    ///
    /// # Arguments
    ///
    /// * `context` - Mutable contextual evaluation being constructed.
    /// * `candidate` - Bombardment candidate being evaluated.
    /// * `analysis` - Current game analysis containing visible ships.
    /// * `own_position` - Current position of the controlled ship.
    /// * `own_hull` - Current hull integrity.
    /// * `params` - Game parameters containing hull strength and bombardment
    ///   range.
    fn evaluate_bombard(
        context: &mut ContextualValues,
        candidate: &Candidate,
        analysis: &GameAnalysis,
        own_position: Cell,
        own_hull: u32,
        params: &Params,
    ) {
        let Some(Target::Ship(target_id)) = candidate.target else {
            return;
        };

        let Some(target) = analysis.visible_ships.iter().find(|ship| ship.id == target_id) else {
            return;
        };

        let distance = own_position.distance(target.position);

        let range = params.bombard_range.max(1);

        let opportunity = (1.0 - distance as f64 / (range as f64 + 1.0)).clamp(0.0, 1.0);

        let hull_ratio = if params.hull_strength == 0 {
            0.0
        } else {
            own_hull as f64 / params.hull_strength as f64
        };

        let enemy_threat = Self::danger_level(Some(distance), params.bombard_range);

        context.set(PersonalityTrait::Aggression, 0.9);
        context.set(PersonalityTrait::Opportunism, opportunity);
        context.set(PersonalityTrait::RiskTolerance, hull_ratio);
        context.set(PersonalityTrait::Defensiveness, enemy_threat);
        context.set(PersonalityTrait::Caution, hull_ratio * (1.0 - enemy_threat * 0.5));
        context.set(PersonalityTrait::TerritorialControl, enemy_threat);
        context.set(PersonalityTrait::Adaptability, opportunity);
    }

    /// Evaluates a candidate that declares the discovery of the treasure.
    ///
    /// Declaration receives maximum confidence only when the treasure is
    /// uniquely identified at the controlled ship's current position and
    /// the strategic plan is in the `Declare` phase.
    ///
    /// Otherwise, the confidence assigned to the relevant personality traits
    /// is zero.
    ///
    /// # Arguments
    ///
    /// * `context` - Mutable contextual evaluation being constructed.
    /// * `analysis` - Current game analysis containing possible treasure cells.
    /// * `plan` - Current strategic plan and phase.
    /// * `own_position` - Current position of the controlled ship.
    fn evaluate_declare(context: &mut ContextualValues, analysis: &GameAnalysis, plan: &GamePlan, own_position: Cell) {
        let treasure_known = analysis.treasure_candidates.len() == 1 && analysis.treasure_candidates[0] == own_position;

        let correct_phase = plan.phase == GamePhase::Declare;

        let confidence = if treasure_known && correct_phase { 1.0 } else { 0.0 };

        context.set(PersonalityTrait::ClueSeeking, confidence);
        context.set(PersonalityTrait::Opportunism, confidence);
        context.set(PersonalityTrait::RiskTolerance, confidence);
        context.set(PersonalityTrait::Caution, confidence);
        context.set(PersonalityTrait::Adaptability, confidence);
    }

    /// Evaluates a hold candidate according to the current threat and hull state.
    ///
    /// Holding is evaluated primarily in terms of defensive behaviour
    /// and caution. The values depend on the proximity of visible enemies
    /// and the proportion of hull integrity remaining.
    ///
    /// The vulnerability value increases as the ship loses hull integrity.
    /// Exploration, clue-seeking, aggression, and opportunism are assigned
    /// zero because holding does not directly advance those objectives.
    ///
    /// # Arguments
    ///
    /// * `context` - Mutable contextual evaluation being constructed.
    /// * `analysis` - Current game analysis containing visible ships.
    /// * `own_position` - Current position of the controlled ship.
    /// * `own_hull` - Current hull integrity.
    /// * `params` - Game parameters containing vision range and hull strength.
    fn evaluate_hold(
        context: &mut ContextualValues,
        analysis: &GameAnalysis,
        own_position: Cell,
        own_hull: u32,
        params: &Params,
    ) {
        let nearest_enemy = Self::nearest_enemy_distance(own_position, &analysis.visible_ships);

        let danger = Self::danger_level(nearest_enemy, params.vision_range);

        let hull_ratio = if params.hull_strength == 0 {
            0.0
        } else {
            own_hull as f64 / params.hull_strength as f64
        };

        let vulnerable = 1.0 - hull_ratio;

        context.set(PersonalityTrait::Defensiveness, danger * vulnerable);
        context.set(PersonalityTrait::Caution, danger * vulnerable);
        context.set(PersonalityTrait::RiskTolerance, 1.0 - danger);
        context.set(PersonalityTrait::Aggression, 0.0);
        context.set(PersonalityTrait::Exploration, 0.0);
        context.set(PersonalityTrait::ClueSeeking, 0.0);
        context.set(PersonalityTrait::Opportunism, 0.0);
        context.set(PersonalityTrait::Adaptability, danger);
    }

    /// Finds the distance to the nearest visible enemy ship.
    ///
    /// The distance is calculated using the hexagonal grid distance
    /// between the supplied position and each visible ship.
    ///
    /// # Arguments
    ///
    /// * `position` - Position from which distances are calculated.
    /// * `ships` - Collection of currently visible ships.
    ///
    /// # Returns
    ///
    /// The minimum distance to a visible ship, or `None` if no ships
    /// are visible.
    fn nearest_enemy_distance(position: Cell, ships: &[VisibleShip]) -> Option<u32> {
        ships.iter().map(|ship| position.distance(ship.position)).min()
    }

    /// Converts the distance to the nearest enemy into a normalized danger value.
    ///
    /// Danger is calculated only when the enemy is within the specified
    /// range and the range is greater than zero.
    ///
    /// The value increases as the enemy gets closer:
    ///
    /// * `1.0` represents the highest danger at distance zero.
    /// * Values between `0.0` and `1.0` represent progressively lower danger.
    /// * `0.0` represents no detected danger within the specified range.
    ///
    /// # Arguments
    ///
    /// * `distance` - Distance to the nearest enemy, if one is visible.
    /// * `range` - Maximum distance at which danger is considered.
    ///
    /// # Returns
    ///
    /// A danger value between `0.0` and `1.0`.
    fn danger_level(distance: Option<u32>, range: u32) -> f64 {
        match distance {
            Some(distance) if range > 0 && distance <= range => 1.0 - distance as f64 / (range as f64 + 1.0),
            _ => 0.0,
        }
    }

    /// Measures progress towards the nearest possible treasure location.
    ///
    /// The minimum distance from the current position and the candidate
    /// destination to any known treasure candidate is calculated.
    ///
    /// The result is:
    ///
    /// * `1.0` if the destination is closer to a treasure candidate.
    /// * `0.5` if the distance remains unchanged.
    /// * `0.0` if the destination is farther away.
    ///
    /// If no treasure candidates are available, the method returns `0.5`,
    /// representing a neutral evaluation.
    ///
    /// # Arguments
    ///
    /// * `current` - Current position of the controlled ship.
    /// * `destination` - Position reached by the candidate movement.
    /// * `targets` - Possible treasure locations.
    ///
    /// # Returns
    ///
    /// A discrete progress value between `0.0` and `1.0`.
    fn distance_progress(current: Cell, destination: Cell, targets: &[Cell]) -> f64 {
        let Some(current_distance) = targets.iter().map(|target| current.distance(*target)).min() else {
            return 0.5;
        };

        let Some(next_distance) = targets.iter().map(|target| destination.distance(*target)).min() else {
            return 0.5;
        };

        if next_distance < current_distance {
            1.0
        } else if next_distance == current_distance {
            0.5
        } else {
            0.0
        }
    }
}
