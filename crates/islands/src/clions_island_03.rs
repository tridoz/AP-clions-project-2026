use clues::Bound;
use islandtrait::island::{HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse};
use islandtrait::types::{Clue, Round, ShipId};
use std::collections::BTreeMap;

struct Progress {
    ship_id: ShipId,
    is_moored: bool,
    island_answer: usize,
    wait_rounds: u32,
}

struct Visit {
    ship: ShipId,
    moored_at: Round,
    clue_given: bool,
}

//DANTE CAMPIDELLI
///Key features of this island:
///  - only 1 berth at a time
///  - clue timer does NOT reset after leaving the island
///  - gives stronger clues as time passes, up to 5 clues given until `has_more_to_offer` is false
///  - can re-moor even after the ship obtained all clues
///  - offers `ask_history`.
pub struct ClionsIsland03 {
    clues: Vec<Clue>,
    berth: Option<Visit>,
    round: Round,
}

fn largest_ok(clue: Clue, map_rad: u32, cap: u32) -> Option<u32> {
    for n in (1..=cap).rev() {
        if clue.weaken(map_rad, n).is_ok() {
            return Some(n);
        }
    }
    None
}
/// How clues get weakened based on their nature
fn max_weakening(clue: Clue, map_rad: u32) -> u32 {
    match clue {
        Clue::Within { centre, radius } => {
            let offset = (centre.q.unsigned_abs() + centre.r.unsigned_abs() + centre.s().unsigned_abs()) / 2;
            let covers_all = offset + map_rad;
            covers_all.saturating_sub(radius) / 2
        }
        Clue::Beyond { radius, .. } => radius / 2,
        Clue::HalfPlane { bound, .. } => {
            let radius = i64::from(map_rad);
            let gap = match bound {
                Bound::AtLeast(k) => i64::from(k) + radius,
                Bound::AtMost(k) => radius - i64::from(k),
            };
            u32::try_from(gap.max(0)).unwrap_or(0) / 2
        }
        Clue::Nearer { .. } => largest_ok(clue, map_rad, map_rad / 2).unwrap_or(0),
        _ => 0, // in case of other clues, don't weaken
    }
}

fn build_clues(original: Clue, map_rad: u32) -> Vec<Clue> {
    let max_amount = max_weakening(original, map_rad);
    let mut clues = Vec::new();

    let amounts = [max_amount, max_amount * 3 / 4, max_amount / 2, max_amount / 4]; //last's clue amount is 0

    for amount in amounts {
        if let Ok(weakened) = original.weaken(map_rad, amount) {
            if weakened != original && clues.last() != Some(&weakened) {
                clues.push(weakened);
            }
        }
    }

    clues.push(original);
    clues
}

impl Island for ClionsIsland03 {
    fn new(init: IslandInit) -> Self
    where
        Self: Sized,
    {
        let original = init.clue;
        let map_radius = init.params.archipelago_radius;

        Self {
            clues: build_clues(original, map_radius),
            berth: None,
            round: 1,
        }
    }

    fn can_moor(&self, _ship: ShipId) -> MoorResponse {
        MoorResponse::Accepted
    }

    fn is_moored(&self, _ship: ShipId) -> bool {
        false
    }

    fn moor(&mut self, _ship: ShipId) {}

    fn ask_clue(&mut self, _ship: ShipId) -> IslandResponse {
        // needs to keep track of the different ships that come
        // if ship[n] history of berthing == 0 then weakened clue
        // [...]
        //ship[n] history of berthing == 3 then full clue
        // ship[n] history of berthing > 3 then nothing more
        // also consider time_since_last_clue_given
        // 1 round to ask for mooring, 1 round to ask/recieve clue, 1 to leave
        // lets say for now there has to be r rounds (i want to make it expensive based on archipelago radius) wait in between each clue given
        // if ship leaves the isalnd keeps track of when the ship n last receieved a clue
        // if the ship comes back and time since last clue > r, then clue is given, if not wait
        //aka, ship moores, ask clue, clue granted, ship does not leave, ask clue, refused. ship leaves, comes back, if waiting time is not over yet, wait, if next round asks again, refused (unless the next round in disucssion is the one where waiting time is over), ship leaves again. comes back, now the wait time is actually over, clue is given, repeat.
        // on first ask if first visit or wait time is over -> give clue (up to 4 times, stronger clue each time untill nothing more), if not -> wait
        //Refused is only for a second ask during the same visit,

        IslandResponse::NothingMore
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
    fn largest_ok_finds_the_map_limit() {
        let clue = Clue::Nearer {
            a: Cell { q: 0, r: 0 },
            b: Cell { q: 3, r: 0 },
        };
        assert_eq!(largest_ok(clue, 12, 6), Some(4));
    }
}
