use crate::magi_system_2::decision::ActionType;
use geometry::Cell;
use shared::{IslandId, ShipId};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    Cell(Cell),
    Island(IslandId),
    Ship(ShipId),
}

#[derive(Debug, Clone)]
pub struct Candidate {
    pub action: ActionType,
    pub target: Option<Target>,
}
