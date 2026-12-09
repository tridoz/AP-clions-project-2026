use islandtrait::island::{HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse};
use islandtrait::types::{Clue, Round, ShipId};

//DANTE CAMPIDELLI
///Key features of this island:
///  - only 1 berth at a time
///  - clue timer does NOT reset after leaving the island
///  - gives stronger clues as time passes, total of 4 clues given until `has_more_to_offer` is false
///  - can re-moor even after the ship obtained all clues
///  - offers `ask_history`.
pub struct ClionsIsland03 {}

impl Island for ClionsIsland03 {
    fn new(_init: IslandInit) -> Self {
        Self {}
    }

    fn can_moor(&self, _ship: ShipId) -> MoorResponse {
        MoorResponse::Accepted
    }

    fn moor(&mut self, _ship: ShipId) {}

    fn ask_clue(&mut self, _ship: ShipId) -> IslandResponse {
        IslandResponse::Refused
    }

    fn is_moored(&self, _ship: ShipId) -> bool {
        false
    }

    fn leave_berth(&mut self, _ship: ShipId) {}

    fn remaining_wait(&self, _ship: ShipId) -> Option<u32> {
        Some(0)
    }

    fn round_advance(&mut self, _round: Round) {}

    fn has_more_to_offer(&self, _ship: ShipId) -> bool {
        true
    }

    fn ask_history(&mut self, _requester: ShipId) -> HistoryResponse {
        OptionalServiceResponse::Refused
    }
}

//tests WIP

#[cfg(test)]

mod tests {
    use super::*;
    use geometry::Cell;
    use islandtrait::types::Params;

    //TO DO:
    #[test]

    fn test_to_be_made() {}
}
