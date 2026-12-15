use crate::magi_system::shipviewsnapshot::ShipViewSnapshot;
use crate::{magi_system::results_personalities::*, ship_memory::ShipMemory, tracker::Tracker};
use clions_map::clions_map::ClionsMap;
use geometry::Cell;
use shared::{IslandId, Params, ShipId};

pub trait Magi {
    fn traits(&self) -> &PersonalityTraits;

    fn actions_map(&self) -> &ActionPersonalityMap;

    fn evaluate_action_type(&mut self) -> &Option<MagiDecision>;

    fn evaluate_cell_to_move(&mut self) -> Option<Cell>;

    fn evaluate_island_to_moor(&mut self) -> Option<IslandId>;

    fn evaluate_ship_to_bombard(&mut self) -> Option<ShipId>;

    // fn evaluate_propose_alliance_to(&mut self) -> ShipId;

    // fn evaluate_accept_alliace_to(&mut self) -> ShipId;

    fn make_decision(
        &mut self,
        mem: &ShipMemory,
        tracker: &Tracker,
        view: &ShipViewSnapshot,
        params: &Params,
        map: &ClionsMap,
    ) -> ();
}
