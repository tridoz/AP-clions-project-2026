use geometry::Cell;
use shared::{IslandId, Round};

use crate::magi_system_2::controller::MagiEvaluation;
use crate::magi_system_2::decision::FinalDecision;
use crate::magi_system_2::game_phase::GamePhase;

/// Complete snapshot of a MAGI decision at a given round.
#[derive(Debug, Clone)]
pub struct DecisionSnapshot {
    pub round: Round,

    pub position: Cell,
    pub hull: u32,

    pub phase: GamePhase,
    pub current_island: Option<IslandId>,

    pub decision: FinalDecision,

    pub evaluation: MagiEvaluation,
}
