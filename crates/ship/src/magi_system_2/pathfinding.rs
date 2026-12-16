use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use geometry::{Cell, Direction, Map, Terrain};
use shared::{IslandId, Round};
use wind::wind_at;

/// Movement directions available on the hexagonal grid.
const DIRECTIONS: [Direction; 6] = [
    Direction::East,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::West,
    Direction::SouthWest,
    Direction::SouthEast,
];

/// Maximum simulation round considered by the pathfinding algorithm.
const MAX_ROUNDS: u32 = 200;

/// Configuration required to calculate a movement path.
///
/// The configuration provides the initial weather conditions and the
/// ship's current hull state. Weather is recalculated for each simulated
/// round using the supplied seed.
#[derive(Debug, Clone, Copy)]
pub struct PathfindingConfig {
    /// Seed used to determine the weather for each simulated round.
    pub weather_seed: u64,

    /// Round from which the pathfinding simulation starts.
    pub round: Round,

    /// Current remaining hull strength of the ship.
    pub hull: u32,

    /// Maximum hull strength of the ship.
    ///
    /// This value determines the damage received when entering rock terrain.
    pub hull_strength: u32,
}

/// Represents one movement in a calculated path.
///
/// Each step records the cell being left, the destination cell, the direction
/// of movement, and the wind direction associated with the next round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MovementStep {
    /// Cell occupied before performing this movement.
    pub current_cell: Cell,

    /// Cell reached after performing this movement.
    pub next_cell: Cell,

    /// Direction in which the ship moves.
    pub movement_direction: Direction,

    /// Wind direction for the round associated with this movement.
    pub next_wind_direction: Direction,
}

/// Returns the direction opposite to the supplied direction.
///
/// This is used to determine which movement direction is forbidden
/// by the current wind.
///
/// # Parameters
///
/// - `direction`: Direction whose opposite must be calculated.
///
/// # Returns
///
/// The direction directly opposite to the input direction.
pub fn opposite(direction: Direction) -> Direction {
    match direction {
        Direction::East => Direction::West,
        Direction::NorthEast => Direction::SouthWest,
        Direction::NorthWest => Direction::SouthEast,
        Direction::West => Direction::East,
        Direction::SouthWest => Direction::NorthEast,
        Direction::SouthEast => Direction::NorthWest,
    }
}

/// Determines whether a terrain type can be traversed by the ship.
///
/// Clear water and rock cells are traversable. Islands, cliffs, and cells
/// outside the map are not considered traversable.
///
/// # Parameters
///
/// - `terrain`: Terrain information for the cell being checked.
///
/// # Returns
///
/// `true` if the terrain is clear water or rock, otherwise `false`.
fn is_traversable(terrain: Option<Terrain>) -> bool {
    matches!(terrain, Some(Terrain::Clear | Terrain::Rock))
}

/// Calculates the hull damage caused by entering a rock cell.
///
/// The damage is defined as half of the ship's maximum hull strength,
/// rounded up to the nearest integer.
///
/// # Parameters
///
/// - `config`: Pathfinding configuration containing the maximum hull strength.
///
/// # Returns
///
/// The amount of hull damage received when entering a rock cell.
fn rock_damage(config: &PathfindingConfig) -> u32 {
    config.hull_strength.div_ceil(2)
}

/// Returns the movement cost associated with a terrain type.
///
/// Clear water has the standard movement cost, while rock terrain has
/// a higher cost to discourage routes that damage the ship.
///
/// Islands and cliffs are assigned the maximum integer value because
/// they cannot be traversed.
///
/// # Parameters
///
/// - `terrain`: Terrain type of the destination cell.
///
/// # Returns
///
/// The movement cost for the specified terrain.
fn movement_cost(terrain: Terrain) -> u32 {
    match terrain {
        Terrain::Clear => 1,
        Terrain::Rock => 2,
        Terrain::Island(_) | Terrain::Cliff => u32::MAX,
    }
}

/// Finds the lowest-cost path from a starting cell to a single destination.
///
/// This is a convenience wrapper around [`find_path_to_any`], which performs
/// the actual pathfinding and supports multiple possible destinations.
///
/// # Parameters
///
/// - `map`: Map used to inspect terrain and validate movement.
/// - `start`: Initial position of the ship.
/// - `target`: Destination cell.
/// - `config`: Initial weather, round, and hull configuration.
///
/// # Returns
///
/// The calculated sequence of movement steps, or `None` if no valid path
/// can be found.
pub fn find_path(map: &impl Map, start: Cell, target: Cell, config: &PathfindingConfig) -> Option<Vec<MovementStep>> {
    find_path_to_any(map, start, &[target], config)
}

/// Finds the lowest-cost path from a starting cell to any valid target.
///
/// The function uses the A* search algorithm. Its search state includes
/// the ship's position, current round, and remaining hull strength:
///
/// - Position determines the ship's location on the hexagonal grid.
/// - Round determines the wind direction and remaining time.
/// - Hull strength determines whether additional rock cells can be crossed.
///
/// Each movement advances the simulation by one round. Moving against
/// the wind is forbidden, entering rock terrain consumes hull, and the
/// movement cost depends on the destination terrain.
///
/// The heuristic is the minimum hexagonal distance from the current cell
/// to any valid target. The algorithm stops when it reaches a target or
/// exhausts all reachable states within the round limit.
///
/// # Parameters
///
/// - `map`: Map used to inspect terrain and validate movement.
/// - `start`: Initial position of the ship.
/// - `targets`: Candidate destination cells. Only traversable cells are retained.
/// - `config`: Initial weather, round, and hull configuration.
///
/// # Returns
///
/// A sequence of movement steps leading to the lowest-cost reachable target,
/// an empty path if the starting cell is already a target, or `None` if no
/// valid path can be found.
pub fn find_path_to_any(
    map: &impl Map,
    start: Cell,
    targets: &[Cell],
    config: &PathfindingConfig,
) -> Option<Vec<MovementStep>> {
    let start_round = config.round;

    if start_round >= MAX_ROUNDS || config.hull == 0 {
        return None;
    }

    if !is_traversable(map.terrain(start)) {
        return None;
    }

    // Only valid water destinations are accepted.
    let targets: HashSet<Cell> = targets
        .iter()
        .copied()
        .filter(|cell| is_traversable(map.terrain(*cell)))
        .collect();

    if targets.is_empty() {
        return None;
    }

    if targets.contains(&start) {
        return Some(Vec::new());
    }

    let damage = rock_damage(config);

    // State: (q, r, round, remaining hull).
    type State = (i32, i32, u32, u32);

    let start_state: State = (start.q, start.r, start_round, config.hull);

    // Hexagonal distance to the nearest target.
    let heuristic = |cell: Cell| -> u32 { targets.iter().map(|target| cell.distance(*target)).min().unwrap_or(0) };

    let mut open_set = BinaryHeap::new();

    open_set.push(Reverse((
        heuristic(start),
        0_u32,
        start.q,
        start.r,
        start_round,
        config.hull,
    )));

    let mut g_score: HashMap<State, u32> = HashMap::new();
    g_score.insert(start_state, 0);

    let mut came_from: HashMap<State, (State, Direction)> = HashMap::new();

    while let Some(Reverse((_, cost, q, r, current_round, hull))) = open_set.pop() {
        let current_state = (q, r, current_round, hull);

        if g_score.get(&current_state).copied() != Some(cost) {
            continue;
        }

        let current_cell = Cell { q, r };

        // Destination reached.
        if targets.contains(&current_cell) {
            let mut path = Vec::new();
            let mut state = current_state;

            // Reconstruct the path by following predecessor states.
            while state != start_state {
                let (previous_state, direction) = *came_from.get(&state)?;

                let previous_cell = Cell {
                    q: previous_state.0,
                    r: previous_state.1,
                };

                let next_cell = Cell { q: state.0, r: state.1 };

                path.push(MovementStep {
                    current_cell: previous_cell,
                    next_cell,
                    movement_direction: direction,
                    next_wind_direction: wind_at(config.weather_seed, previous_state.2),
                });

                state = previous_state;
            }

            path.reverse();

            return Some(path);
        }

        if current_round >= MAX_ROUNDS {
            continue;
        }

        let wind = wind_at(config.weather_seed, current_round);
        let forbidden_direction = opposite(wind);

        for direction in DIRECTIONS {
            // Moving directly against the wind is forbidden.
            if direction == forbidden_direction {
                continue;
            }

            let next_cell = current_cell.neighbour(direction);

            let Some(terrain) = map.terrain(next_cell) else {
                continue;
            };

            if !is_traversable(Some(terrain)) {
                continue;
            }

            // Calculate hull after entering the next cell.
            let next_hull = match terrain {
                Terrain::Rock => {
                    if hull <= damage {
                        continue;
                    }

                    hull - damage
                }
                Terrain::Clear => hull,
                Terrain::Island(_) | Terrain::Cliff => continue,
            };

            let step_cost = movement_cost(terrain);

            let next_cost = cost.saturating_add(step_cost);
            let next_round = current_round + 1;

            let next_state = (next_cell.q, next_cell.r, next_round, next_hull);

            let previous_cost = g_score.get(&next_state).copied().unwrap_or(u32::MAX);

            if next_cost >= previous_cost {
                continue;
            }

            g_score.insert(next_state, next_cost);

            came_from.insert(next_state, (current_state, direction));

            let f_score = next_cost + heuristic(next_cell);

            open_set.push(Reverse((
                f_score,
                next_cost,
                next_cell.q,
                next_cell.r,
                next_round,
                next_hull,
            )));
        }
    }

    None
}

/// Finds a path from the starting cell to the navigable perimeter
/// surrounding a specified island.
///
/// The function scans the map's hexagonal disc, identifies cells belonging
/// to the requested island, and collects their traversable neighboring cells.
/// These neighboring cells become the possible destinations for the search.
///
/// This allows the ship to reach an island without attempting to enter
/// an island terrain cell directly.
///
/// # Parameters
///
/// - `map`: Map containing the island and surrounding terrain.
/// - `start`: Initial position of the ship.
/// - `island_id`: Identifier of the island to approach.
/// - `config`: Initial weather, round, and hull configuration.
///
/// # Returns
///
/// The lowest-cost path to any traversable cell adjacent to the specified
/// island, or `None` if no valid path exists.
pub fn find_path_to_island(
    map: &impl Map,
    start: Cell,
    island_id: IslandId,
    config: &PathfindingConfig,
) -> Option<Vec<MovementStep>> {
    let center = Cell { q: 0, r: 0 };

    let mut targets = HashSet::new();

    for cell in center.disc(map.radius()) {
        if map.terrain(cell) != Some(Terrain::Island(island_id)) {
            continue;
        }

        for direction in DIRECTIONS {
            let neighbour = cell.neighbour(direction);

            if is_traversable(map.terrain(neighbour)) {
                targets.insert(neighbour);
            }
        }
    }

    let targets: Vec<Cell> = targets.into_iter().collect();

    find_path_to_any(map, start, &targets, config)
}

/// Validates a previously calculated movement path against the current
/// map and pathfinding configuration.
///
/// Every step is checked for:
/// - Continuity with the preceding position.
/// - Compliance with the wind direction for that round.
/// - Correct correspondence between movement direction and destination cell.
/// - Consistency of the recorded wind direction.
/// - Valid destination terrain.
/// - Sufficient remaining hull strength when entering rock terrain.
///
/// The function also checks that the complete path does not exceed
/// the maximum allowed simulation round.
///
/// # Parameters
///
/// - `map`: Map against which the path is validated.
/// - `start`: Expected starting position of the ship.
/// - `path`: Sequence of movement steps to validate.
/// - `config`: Initial weather, round, and hull configuration.
///
/// # Returns
///
/// `true` if every step is valid and the path respects the round limit,
/// otherwise `false`.
pub fn validate_path(map: &impl Map, start: Cell, path: &[MovementStep], config: &PathfindingConfig) -> bool {
    let mut current_cell = start;
    let mut current_hull = config.hull;

    if config.round + path.len() as u32 > MAX_ROUNDS {
        return false;
    }

    let damage = rock_damage(config);

    for (index, step) in path.iter().enumerate() {
        let round = config.round + index as u32;
        let wind = wind_at(config.weather_seed, round);

        if step.current_cell != current_cell {
            return false;
        }

        if step.movement_direction == opposite(wind) {
            return false;
        }

        if step.current_cell.neighbour(step.movement_direction) != step.next_cell {
            return false;
        }

        if step.next_wind_direction != wind {
            return false;
        }

        let Some(terrain) = map.terrain(step.next_cell) else {
            return false;
        };

        match terrain {
            Terrain::Clear => {}
            Terrain::Rock => {
                if current_hull <= damage {
                    return false;
                }

                current_hull -= damage;
            }
            Terrain::Island(_) | Terrain::Cliff => {
                return false;
            }
        }

        current_cell = step.next_cell;
    }

    true
}
