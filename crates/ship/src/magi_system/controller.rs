use std::collections::HashMap;

use crate::decision;
use crate::magi_system::balthasar::Balthasar;
use crate::magi_system::casper::Casper;
use crate::magi_system::magi::Magi;
use crate::magi_system::melchior::Melchior;
use crate::magi_system::shipviewsnapshot::ShipViewSnapshot;

use crate::magi_system::results_personalities::*;

use crate::ship_memory::ShipMemory;
use crate::tracker::Tracker;

use views::{ShipStatus, ShipView};

use clions_map::clions_map::ClionsMap;
use geometry::Cell;
use shared::{IslandId, Params, ShipId};

pub struct Controller {
    mel: Melchior,
    cas: Casper,
    bal: Balthasar,
}

#[derive(Hash, Eq, PartialEq)]
pub struct Target {
    pub ship: Option<ShipId>,
    pub cell: Option<Cell>,
    pub island: Option<IslandId>,
}

impl Controller {
    pub fn new() -> Self {
        Self {
            mel: Melchior::new(),
            cas: Casper::new(),
            bal: Balthasar::new(),
        }
    }

    fn calculate_action(
        &mut self,
        mem: &ShipMemory,
        tracker: &Tracker,
        view: &ShipViewSnapshot,
        params: &Params,
        map: &ClionsMap,
    ) -> (ActionType, Option<Target>) {
        let (mel_res, cas_res, bal_res) = std::thread::scope(|s| {
            let mel = s.spawn(|| {
                self.mel.make_decision(mem, tracker, view, params, map);
                self.mel.evaluate_action_type()
            });

            let cas = s.spawn(|| {
                self.cas.make_decision(mem, tracker, view, params, map);
                self.cas.evaluate_action_type()
            });

            let bal = s.spawn(|| {
                self.bal.make_decision(mem, tracker, view, params, map);
                self.bal.evaluate_action_type()
            });

            (mel.join().unwrap(), cas.join().unwrap(), bal.join().unwrap())
        });

        let mut total_res = EvaluatedResults::new();

        for decision in [&mel_res, &cas_res, &bal_res]
            .into_iter()
            .filter_map(|decision| decision.as_ref())
        {
            for item in decision.results.results.iter() {
                let current = total_res.get(item.action_type).unwrap();

                total_res.set(item.action_type, current + item.value);
            }
        }

        total_res.results.sort_by(|a, b| b.value.partial_cmp(&a.value).unwrap());

        let best_action = total_res.results[0].action_type;

        let decisions = [mel_res.as_ref(), cas_res.as_ref(), bal_res.as_ref()];

        let mut target_scores: HashMap<Target, f64> = HashMap::new();

        for decision in decisions.into_iter().flatten() {
            let score = decision.results.get(best_action).unwrap_or(0.0);

            if score <= 0.0 {
                continue;
            }

            let target = match best_action {
                ActionType::Move => decision.target_cell.map(|cell| Target {
                    ship: None,
                    cell: Some(cell),
                    island: None,
                }),

                ActionType::Moor => decision.target_island.map(|island| Target {
                    ship: None,
                    cell: None,
                    island: Some(island),
                }),

                ActionType::Bombard => decision.target_ship.map(|ship| Target {
                    ship: Some(ship),
                    cell: None,
                    island: None,
                }),

                _ => None,
            };

            if let Some(target) = target {
                *target_scores.entry(target).or_insert(0.0) += score;
            }
        }

        let target = target_scores
            .into_iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(target, _)| target);

        return (best_action, target);
    }

    fn calculate_cell_move(&mut self) -> Cell {
        return Cell { q: 0, r: 0 };
    }

    fn calcualte_island_moor(&mut self) -> IslandId {
        return IslandId(0);
    }

    fn calcualte_ship_bombard(&mut self) -> ShipId {
        return ShipId(0);
    }

    pub fn get_optimal_move(
        &mut self,
        mem: &ShipMemory,
        tracker: &Tracker,
        view: &ShipView,
        params: &Params,
        map: &ClionsMap,
    ) -> decision::Decision {
        let decided_action = self.calculate_action(mem, tracker, &ShipViewSnapshot::from_view(view), params, map);

        match decided_action.0 {
            ActionType::AskClue => {
                return decision::Decision::AskClue;
            }
            ActionType::Hold => {
                return decision::Decision::Hold;
            }
            ActionType::Declare => {
                return decision::Decision::Declare;
            }
            ActionType::Move => match decided_action.1 {
                Some(target) => match target.cell {
                    Some(cell) => decision::Decision::Move(cell),
                    None => decision::Decision::Hold,
                },
                None => decision::Decision::Hold,
            },
            ActionType::Moor => match decided_action.1 {
                Some(target) => match target.island {
                    Some(island) => decision::Decision::Moor(island),
                    None => decision::Decision::Hold,
                },
                None => decision::Decision::Hold,
            },
            ActionType::Bombard => match decided_action.1 {
                Some(target) => match target.ship {
                    Some(ship) => decision::Decision::Bombard(ship),
                    None => decision::Decision::Hold,
                },
                None => decision::Decision::Hold,
            },
            ActionType::AcceptAlliance => {
                return decision::Decision::Hold;
            }
            ActionType::BreakAlliance => {
                return decision::Decision::Hold;
            }
            ActionType::ProposeAlliance => {
                return decision::Decision::Hold;
            }
        }
    }
}
