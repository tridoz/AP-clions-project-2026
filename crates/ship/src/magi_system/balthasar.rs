use crate::magi_system::results_personalities::*;
use crate::magi_system::shipviewsnapshot::ShipViewSnapshot;
use crate::{magi_system::magi::Magi, magi_system::pathfinding::*, ship_memory::ShipMemory, tracker::Tracker};
use clions_map::clions_map::ClionsMap;
use geometry::{Cell, Map, Terrain};
use shared::{IslandId, Params, ShipId};
use views::{ShipStatus, ShipView};

pub struct Balthasar {
    traits: PersonalityTraits,
    action_map: ActionPersonalityMap,
    choosen_results: ChoosenResults,
    evaluated_results: EvaluatedResults,

    target_cell: Option<Cell>,
    target_island: Option<IslandId>,
    target_ship: Option<ShipId>,

    decision: Option<MagiDecision>,
}

impl Balthasar {
    pub fn new() -> Self {
        Self {
            traits: PersonalityTraits {
                traits: vec![
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::Aggression,
                        value: 0.50,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::Defensiveness,
                        value: 0.50,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::RiskTolerance,
                        value: 0.50,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::ClueSeeking,
                        value: 0.70,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::Exploration,
                        value: 0.65,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::TerritorialControl,
                        value: 0.50,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::Cooperation,
                        value: 0.60,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::Opportunism,
                        value: 0.50,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::Caution,
                        value: 0.60,
                    },
                    PersonalityTrait {
                        trait_type: PersonalityTraitType::Adaptability,
                        value: 0.95,
                    },
                ],
            },
            choosen_results: ChoosenResults::new(),
            action_map: ActionPersonalityMap::new(),
            evaluated_results: EvaluatedResults::new(),
            target_cell: None,
            target_island: None,
            target_ship: None,
            decision: None,
        }
    }
}

impl Magi for Balthasar {
    fn traits(&self) -> &PersonalityTraits {
        &self.traits
    }

    fn actions_map(&self) -> &ActionPersonalityMap {
        &self.action_map
    }

    fn make_decision(
        &mut self,
        mem: &ShipMemory,
        tracker: &Tracker,
        view: &ShipViewSnapshot,
        params: &Params,
        map: &ClionsMap,
    ) {
        let position = mem.position();

        // Reset dei punteggi e dei bersagli.
        for action in [
            ActionType::Move,
            ActionType::Moor,
            ActionType::AskClue,
            ActionType::Bombard,
            ActionType::ProposeAlliance,
            ActionType::AcceptAlliance,
            ActionType::BreakAlliance,
            ActionType::Declare,
            ActionType::Hold,
        ] {
            self.choosen_results.set(action, 0.0);
        }

        self.target_cell = None;
        self.target_island = None;
        self.target_ship = None;

        // =========================================================
        // PIANO STRATEGICO
        // =========================================================

        let visiting_order = make_island_vitising_order(map, position);

        let next_island = visiting_order.first().map(|(island_id, _)| *island_id);

        let planned_path = visiting_order.first().map(|(_, path)| path);

        let planned_target = planned_path.and_then(|path| path.last()).map(|step| step.next_cell);

        let planned_next = planned_path.and_then(|path| path.first()).map(|step| step.next_cell);

        // =========================================================
        // MOVE
        // =========================================================

        let occupied_cells: Vec<Cell> = view
            .ship_positions
            .iter()
            .filter_map(|(_, ship_position)| *ship_position)
            .collect();

        let treasure_possibilities = tracker.possibilities();

        let mut best_move: Option<(Cell, f64, bool)> = None;

        let current_target_distance = planned_target.map(|target| position.distance(target) as f64);

        let current_treasure_distance = if treasure_possibilities.is_empty() {
            None
        } else {
            Some(
                treasure_possibilities
                    .iter()
                    .map(|cell| position.distance(*cell) as f64)
                    .sum::<f64>()
                    / treasure_possibilities.len() as f64,
            )
        };

        for neighbour in position.neighbours() {
            // -----------------------------------------------------
            // Verifica navigabilità.
            // -----------------------------------------------------

            let terrain = match map.terrain(neighbour) {
                Some(Terrain::Clear) => Terrain::Clear,
                Some(Terrain::Rock) => Terrain::Rock,
                _ => continue,
            };

            // Non entrare in una cella occupata.
            if occupied_cells.contains(&neighbour) {
                continue;
            }

            // Una roccia danneggia lo scafo.
            // Evitiamo una mossa che causerebbe l'affondamento.
            let rock_damage = params.hull_strength / 2;

            if terrain == Terrain::Rock && mem.hull() <= rock_damage {
                continue;
            }

            // -----------------------------------------------------
            // Valutazione del progresso verso l'isola.
            // -----------------------------------------------------

            let island_progress = match (current_target_distance, planned_target) {
                (Some(current_distance), Some(target)) => {
                    let next_distance = neighbour.distance(target) as f64;

                    // +1 se ci avviciniamo, 0 se manteniamo
                    // la distanza, -1 se ci allontaniamo.
                    ((current_distance - next_distance + 1.0) / 2.0).clamp(0.0, 1.0)
                }
                _ => 0.0,
            };

            // -----------------------------------------------------
            // Valutazione del progresso verso il tesoro.
            // -----------------------------------------------------

            let treasure_progress = match current_treasure_distance {
                Some(current_distance) => {
                    let next_distance = treasure_possibilities
                        .iter()
                        .map(|cell| neighbour.distance(*cell) as f64)
                        .sum::<f64>()
                        / treasure_possibilities.len() as f64;

                    ((current_distance - next_distance + 1.0) / 2.0).clamp(0.0, 1.0)
                }
                None => 0.0,
            };

            // -----------------------------------------------------
            // Sicurezza dello scafo.
            // -----------------------------------------------------

            let hull_safety = match terrain {
                Terrain::Clear => 1.0,
                Terrain::Rock => (mem.hull() - rock_damage) as f64 / params.hull_strength.max(1) as f64,
                _ => 0.0,
            }
            .clamp(0.0, 1.0);

            // -----------------------------------------------------
            // Utilità complessiva.
            // -----------------------------------------------------

            let mut utility_sum = 0.0;
            let mut criteria_count = 0;

            // Se esiste un'isola obiettivo, consideriamo il progresso.
            if planned_target.is_some() {
                utility_sum += island_progress;
                criteria_count += 1;
            }

            // Se abbiamo possibilità per il tesoro, consideriamo
            // anche la distanza media da esse.
            if current_treasure_distance.is_some() {
                utility_sum += treasure_progress;
                criteria_count += 1;
            }

            // La sicurezza dello scafo viene sempre considerata.
            utility_sum += hull_safety;
            criteria_count += 1;

            let utility = utility_sum / criteria_count as f64;

            // Preferenza per il percorso pianificato in caso
            // di punteggi equivalenti.
            let follows_path = planned_next == Some(neighbour);

            match best_move {
                None => {
                    best_move = Some((neighbour, utility, follows_path));
                }
                Some((_, best_utility, best_follows_path)) => {
                    let better_utility = utility.total_cmp(&best_utility).is_gt();

                    let equal_but_follows_path =
                        utility.total_cmp(&best_utility).is_eq() && follows_path && !best_follows_path;

                    if better_utility || equal_but_follows_path {
                        best_move = Some((neighbour, utility, follows_path));
                    }
                }
            }
        }

        if let Some((cell, utility, _)) = best_move {
            self.target_cell = Some(cell);

            self.choosen_results.set(ActionType::Move, utility);
        }

        // =========================================================
        // MOOR
        // =========================================================

        if mem.moored_island().is_none() {
            let adjacent_islands: Vec<IslandId> = position
                .neighbours()
                .into_iter()
                .filter_map(|cell| match map.terrain(cell) {
                    Some(Terrain::Island(id)) => Some(id),
                    _ => None,
                })
                .collect();

            // Priorità all'isola prevista dal piano strategico.
            // Non conosciamo lo stato dell'isola: tentiamo l'attracco.
            let island_to_moor = next_island.filter(|id| adjacent_islands.contains(id));

            if let Some(island_id) = island_to_moor {
                self.target_island = Some(island_id);

                // L'attracco è un'opportunità concreta.
                self.choosen_results.set(ActionType::Moor, 1.0);
            }
        }

        // =========================================================
        // ASK CLUE
        // =========================================================

        if mem.moored_island().is_some() {
            let possibilities = tracker.possibilities().len();

            if possibilities > 1 {
                // Più possibilità rimangono, maggiore è l'incertezza.
                let uncertainty = 1.0 - 1.0 / possibilities as f64;

                self.choosen_results.set(ActionType::AskClue, uncertainty);
            }
        }

        // =========================================================
        // BOMBARD
        // =========================================================

        let allied_ship = match &view.ship_status {
            ShipStatus::Afloat { ally, .. } => *ally,
            ShipStatus::Sunk { .. } => None,
        };

        let target_ship = view
            .ship_positions
            .iter()
            .filter_map(|(ship_id, ship_position)| {
                let enemy_position = (*ship_position)?;

                // Non attaccare sé stessi o il proprio alleato.
                if enemy_position == position || allied_ship == Some(*ship_id) {
                    return None;
                }

                let distance = position.distance(enemy_position);

                if distance == 0 || distance > params.bombard_range {
                    return None;
                }

                // Più il bersaglio è vicino, più l'attacco
                // rappresenta un'opportunità immediata.
                let utility = 1.0 - (distance - 1) as f64 / params.bombard_range.max(1) as f64;

                Some((ship_id, utility))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));

        if let Some((ship_id, utility)) = target_ship {
            self.target_ship = Some(*ship_id);

            self.choosen_results.set(ActionType::Bombard, utility);
        }

        // =========================================================
        // DECLARE
        // =========================================================

        if tracker.treasure() == Some(position) {
            self.choosen_results.set(ActionType::Declare, 1.0);
        }

        // =========================================================
        // ALLIANCES
        // =========================================================

        // ShipView non contiene le proposte ricevute.
        // Non assegniamo punteggi senza informazioni sufficienti.
        //
        // ProposeAlliance, AcceptAlliance e BreakAlliance
        // verranno valutate quando saranno disponibili
        // le rispettive informazioni.

        // =========================================================
        // HOLD
        // =========================================================

        let available_actions = [
            ActionType::Move,
            ActionType::Moor,
            ActionType::AskClue,
            ActionType::Bombard,
            ActionType::ProposeAlliance,
            ActionType::AcceptAlliance,
            ActionType::BreakAlliance,
            ActionType::Declare,
        ];

        let has_useful_action = available_actions
            .iter()
            .any(|action| self.choosen_results.get(*action).is_some_and(|score| score > 0.0));

        self.choosen_results
            .set(ActionType::Hold, if has_useful_action { 0.0 } else { 1.0 });
    }

    fn evaluate_action_type(&mut self) -> &Option<MagiDecision> {
        for (action, traits) in &self.action_map.map {
            let mut sum: f64 = 0.0;
            for trait_ in traits.traits.iter() {
                sum = sum + (self.choosen_results.get(*action).unwrap() * self.traits.get(trait_.trait_type).unwrap());
            }
            self.evaluated_results.set(*action, sum);
        }

        self.decision = Some(MagiDecision {
            results: self.evaluated_results.clone(),
            target_cell: self.target_cell,
            target_island: self.target_island,
            target_ship: self.target_ship,
        });

        return &self.decision;
    }

    fn evaluate_cell_to_move(&mut self) -> Option<Cell> {
        self.target_cell
    }

    fn evaluate_island_to_moor(&mut self) -> Option<IslandId> {
        self.target_island
    }

    fn evaluate_ship_to_bombard(&mut self) -> Option<ShipId> {
        self.target_ship
    }
}
