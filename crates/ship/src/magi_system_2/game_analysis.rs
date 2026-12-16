
use std::collections::HashSet;

use geometry::{Cell, Direction, Map, Terrain};
use shared::{Params, Round, ShipId};

use crate::magi_system_2::candidate::{Candidate, Target};
use crate::magi_system_2::decision::ActionType;
use crate::magi_system_2::pathfinding::opposite;
use crate::tracker::Tracker;

use views::{ShipStatus, ShipView};
use wind::wind_at;

/// Contains the information extracted from the current game state that is
/// relevant to the MAGI decision-making system.
///
/// The analysis includes the current wind direction, all legal actions
/// available to the controlled ship, visible enemy ships, and possible
/// treasure locations.
#[derive(Debug, Clone)]
pub struct GameAnalysis {
    /// Wind direction affecting movement during the current round.
    pub current_wind: Direction,

    /// Actions that the controlled ship is legally allowed to perform.
    pub legal_candidates: Vec<Candidate>,

    /// Enemy ships whose positions are currently visible.
    pub visible_ships: Vec<VisibleShip>,

    /// Cells that may contain the treasure according to the tracker.
    pub treasure_candidates: Vec<Cell>,
}

/// Represents an enemy ship visible to the controlled ship.
///
/// Only the information required by the decision-making system is retained:
/// the ship identifier and its currently visible position.
#[derive(Debug, Clone)]
pub struct VisibleShip {
    /// Identifier of the visible ship.
    pub id: ShipId,

    /// Current position of the visible ship on the map.
    pub position: Cell,
}

impl GameAnalysis {
    /// Builds a decision-making snapshot from the current game state.
    ///
    /// The method determines the current wind, extracts visible enemy ships,
    /// retrieves possible treasure locations, and generates the legal
    /// candidates available to the controlled ship.
    ///
    /// A sunk ship receives only the `Hold` action. An afloat ship can move
    /// and potentially moor, depending on its current mooring state and
    /// whether its island visit has been completed.
    ///
    /// Bombardment candidates are generated independently of the mooring
    /// state. Declaring victory is possible only when the tracked treasure
    /// location matches the ship's current position. `Hold` is always added
    /// as a fallback for an afloat ship.
    ///
    /// # Parameters
    ///
    /// - `map`: Map used to inspect terrain and validate movement destinations.
    /// - `view`: Current observation of the controlled ship and other ships.
    /// - `own_ship_id`: Identifier of the ship controlled by this decision system.
    /// - `tracker`: Tracker containing the currently possible treasure locations.
    /// - `params`: Game parameters, including vision, hull damage, and bombardment
    ///   range.
    /// - `weather_seed`: Seed used to determine the weather for the current round.
    /// - `round`: Current simulation round.
    /// - `island_visit_completed`: Indicates whether the current island visit has
    ///   been completed, allowing the ship to leave even if it is still reported
    ///   as moored.
    ///
    /// # Returns
    ///
    /// A `GameAnalysis` containing the current wind, legal action candidates,
    /// visible enemy ships, and possible treasure locations.
    pub fn build<M: Map>(
        map: &M,
        view: &ShipView,
        own_ship_id: ShipId,
        tracker: &Tracker,
        params: &Params,
        weather_seed: u64,
        round: Round,
        island_visit_completed: bool,
    ) -> Self {
        let current_wind = wind_at(weather_seed, round);

        let visible_ships: Vec<VisibleShip> = view
            .ship_position
            .iter()
            .filter_map(|(id, position)| {
                if id == own_ship_id {
                    return None;
                }

                position.map(|position| VisibleShip { id, position })
            })
            .collect();

        let treasure_candidates = tracker.possibilities().clone();

        let mut legal_candidates = Vec::new();

        // A sunk ship cannot perform normal actions.
        let ShipStatus::Afloat {
            position, hull, moored, ..
        } = &view.ship_status
        else {
            legal_candidates.push(Candidate {
                action: ActionType::Hold,
                target: None,
            });

            return Self {
                current_wind,
                legal_candidates,
                visible_ships,
                treasure_candidates,
            };
        };

        // A completed island visit allows the ship to leave,
        // even if the engine still reports it as moored.
        if !moored || island_visit_completed {
            Self::add_move_candidates(
                &mut legal_candidates,
                map,
                *position,
                *hull,
                current_wind,
                params,
                &visible_ships,
            );

            // Mooring is only available when not already moored.
            if !moored {
                Self::add_moor_candidates(&mut legal_candidates, map, *position);
            }
        } else {
            // The ship is still collecting clues.
            legal_candidates.push(Candidate {
                action: ActionType::AskClue,
                target: None,
            });
        }

        // Bombard visible enemy ships within range.
        Self::add_bombard_candidates(
            &mut legal_candidates,
            *position,
            params.bombard_range,
            &visible_ships,
        );

        // Declare only when the treasure is known and we are standing on it.
        if tracker.treasure() == Some(*position) {
            legal_candidates.push(Candidate {
                action: ActionType::Declare,
                target: Some(Target::Cell(*position)),
            });
        }

        // Hold is always a valid fallback.
        legal_candidates.push(Candidate {
            action: ActionType::Hold,
            target: None,
        });

        Self {
            current_wind,
            legal_candidates,
            visible_ships,
            treasure_candidates,
        }
    }

    /// Generates all legal movement candidates from the current position.
    ///
    /// A movement candidate is added only if its destination:
    /// - Is not directly against the current wind.
    /// - Lies within the map boundaries.
    /// - Is not occupied by a visible enemy ship.
    /// - Contains either clear water or rock terrain.
    ///
    /// Entering a rock cell is allowed only if the ship has enough hull
    /// remaining to survive the associated damage.
    ///
    /// The six movement directions are examined in a fixed order.
    ///
    /// # Parameters
    ///
    /// - `candidates`: Vector to which valid movement candidates are appended.
    /// - `map`: Map used to validate destination cells and inspect terrain.
    /// - `position`: Current position of the controlled ship.
    /// - `hull`: Current remaining hull strength.
    /// - `current_wind`: Wind direction affecting movement.
    /// - `params`: Game parameters, including rock damage.
    /// - `visible_ships`: Visible enemy ships used to identify occupied cells.
    fn add_move_candidates<M: Map>(
        candidates: &mut Vec<Candidate>,
        map: &M,
        position: Cell,
        hull: u32,
        current_wind: Direction,
        params: &Params,
        visible_ships: &[VisibleShip],
    ) {
        const DIRECTIONS: [Direction; 6] = [
            Direction::East,
            Direction::NorthEast,
            Direction::NorthWest,
            Direction::West,
            Direction::SouthWest,
            Direction::SouthEast,
        ];

        let occupied: HashSet<Cell> = visible_ships.iter().map(|ship| ship.position).collect();

        for direction in DIRECTIONS {
            // Moving directly against the wind is forbidden.
            if direction == opposite(current_wind) {
                continue;
            }

            let next_cell = position.neighbour(direction);

            if !map.contains(next_cell) {
                continue;
            }

            if occupied.contains(&next_cell) {
                continue;
            }

            match map.terrain(next_cell) {
                Some(Terrain::Clear) => {}

                Some(Terrain::Rock) => {
                    // Entering a rock cell damages the ship.
                    // The ship must survive the damage.
                    if hull <= params.rock_damage() {
                        continue;
                    }
                }

                // Ships cannot enter land cells.
                _ => continue,
            }

            candidates.push(Candidate {
                action: ActionType::Move,
                target: Some(Target::Cell(next_cell)),
            });
        }
    }

    /// Generates mooring candidates for all distinct islands adjacent
    /// to the ship's current position.
    ///
    /// A candidate is created for each island found among the six neighboring
    /// cells. A `HashSet` prevents the same island from being added more than
    /// once, in case multiple neighboring cells belong to it.
    ///
    /// # Parameters
    ///
    /// - `candidates`: Vector to which valid mooring candidates are appended.
    /// - `map`: Map used to inspect the terrain of neighboring cells.
    /// - `position`: Current position of the controlled ship.
    fn add_moor_candidates<M: Map>(
        candidates: &mut Vec<Candidate>,
        map: &M,
        position: Cell,
    ) {
        let mut adjacent_islands = HashSet::new();

        for neighbour in position.neighbours() {
            if let Some(Terrain::Island(island_id)) = map.terrain(neighbour) {
                if adjacent_islands.insert(island_id) {
                    candidates.push(Candidate {
                        action: ActionType::Moor,
                        target: Some(Target::Island(island_id)),
                    });
                }
            }
        }
    }

    /// Generates bombardment candidates for all visible enemy ships
    /// within the configured bombardment range.
    ///
    /// The distance is calculated using the hexagonal grid distance between
    /// the controlled ship and each visible enemy ship.
    ///
    /// # Parameters
    ///
    /// - `candidates`: Vector to which valid bombardment candidates are appended.
    /// - `position`: Current position of the controlled ship.
    /// - `bombard_range`: Maximum allowed distance for bombardment.
    /// - `visible_ships`: Visible enemy ships that can potentially be targeted.
    fn add_bombard_candidates(
        candidates: &mut Vec<Candidate>,
        position: Cell,
        bombard_range: u32,
        visible_ships: &[VisibleShip],
    ) {
        for ship in visible_ships {
            if position.distance(ship.position) <= bombard_range {
                candidates.push(Candidate {
                    action: ActionType::Bombard,
                    target: Some(Target::Ship(ship.id)),
                });
            }
        }
    }
}
