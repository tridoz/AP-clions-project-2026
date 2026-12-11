use clues::Bound;
use islandtrait::island::{HistoryResponse, Island, IslandInit, IslandResponse, MoorResponse, OptionalServiceResponse};
use islandtrait::types::{Clue, Round, ShipId};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Copy, Eq, PartialEq)]
struct Progress {
    received_clues: usize, //to index self.clues[recieved]
    cooldown_ends_at: Round,
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
struct Berth {
    ship: ShipId,
    moored_at: Round,
    gave_clue_this_visit: bool, // only one clue per visit
}

//DANTE CAMPIDELLI
///Key features of this island:
///  - only 1 berth at a time
///  - only 1 clue given per visit
///  - clue timer does NOT reset after leaving the island
///  - gives stronger clues as time passes, up to 5 clues given
///  - can re-moor even after the ship obtained all clues
///  - offers `ask_history`.
pub struct ClionsIsland03 {
    clues: Vec<Clue>,
    berth: Option<Berth>,
    history: BTreeMap<ShipId, Vec<Round>>,
    memory: BTreeMap<ShipId, Progress>,
    round: Round,
    clue_cooldown: u32,
}

impl ClionsIsland03 {
    /// the berth, checks who's moored
    fn berth_of(&self, ship: ShipId) -> Option<Berth> {
        match self.berth {
            Some(berth) if berth.ship == ship => Some(berth),
            _ => None, //should satify clippy, if not -> self.berth.filter(|berth| berth.ship == ship)
        }
    }
}

fn largest_ok(clue: Clue, map_rad: u32, cap: u32) -> Option<u32> {
    // clippy suggests using find, but this should work fine as well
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
        if let Ok(weakened) = original.weaken(map_rad, amount)
            && (weakened != original)
            && (clues.last() != Some(&weakened))
        {
            clues.push(weakened);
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
            history: BTreeMap::new(),
            memory: BTreeMap::new(),
            round: 1,
            clue_cooldown: (map_radius / 2).max(1),
        }
    }

    fn can_moor(&self, ship: ShipId) -> MoorResponse {
        match self.berth {
            Some(berth) if berth.ship == ship => MoorResponse::Refused,
            Some(_) => MoorResponse::NoBerth,
            None => MoorResponse::Accepted,
        }
    }

    fn is_moored(&self, ship: ShipId) -> bool {
        self.berth_of(ship).is_some()
    }

    fn moor(&mut self, ship: ShipId) {
        if self.can_moor(ship) != MoorResponse::Accepted {
            return;
        }

        let berth = Berth {
            ship,
            moored_at: self.round,
            gave_clue_this_visit: false,
        };
        self.berth = Some(berth);

        self.history.entry(ship).or_default().push(self.round);
    }

    // chart increments the global round first, then calls round_advance(round) with the new number
    // round is already the current round
    fn round_advance(&mut self, round: Round) {
        self.round = round;
    }

    /// One clue per visit; the next one only after the cooldown, which keeps
    /// running while the ship is away.    
    fn ask_clue(&mut self, ship: ShipId) -> IslandResponse {
        let Some(mut berth) = self.berth_of(ship) else {
            return IslandResponse::Refused;
        };

        let progress = self.memory.entry(ship).or_default();
        if progress.received_clues >= self.clues.len() {
            return IslandResponse::NothingMore;
        }

        if berth.gave_clue_this_visit {
            return IslandResponse::Refused;
        }

        let waiting_time: u32 = progress.cooldown_ends_at.saturating_sub(self.round);
        if waiting_time > 0 {
            return IslandResponse::Wait(waiting_time);
        }

        let clue = self.clues[progress.received_clues];
        progress.received_clues += 1;
        progress.cooldown_ends_at = self.round.saturating_add(self.clue_cooldown);

        berth.gave_clue_this_visit = true;
        self.berth = Some(berth); // gave copy, put the modified version back

        IslandResponse::Respond(clue)
    }

    fn leave_berth(&mut self, ship: ShipId) {
        if self.is_moored(ship) {
            self.berth = None;
        }
    }

    fn remaining_wait(&self, _ship: ShipId) -> Option<u32> {
        Some(0)
    }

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
