use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap, HashSet};

use geometry::{Cell, Direction, Map, Terrain};

use shared::IslandId;
use wind::wind_at;

use clions_map::clions_map::ClionsMap;

const DIRECTIONS: [Direction; 6] = [
    Direction::East,
    Direction::NorthEast,
    Direction::NorthWest,
    Direction::West,
    Direction::SouthWest,
    Direction::SouthEast,
];

const MAX_ROUNDS: u32 = 200;

pub struct MovementStep {
    pub next_cell: Cell,
    pub current_cell: Cell,
    pub movement_direction: Direction,
    pub next_wind_direction: Direction,
}

/// Returns the direction opposite to the given one.
fn opposite(direction: Direction) -> Direction {
    match direction {
        Direction::East => Direction::West,
        Direction::NorthEast => Direction::SouthWest,
        Direction::NorthWest => Direction::SouthEast,
        Direction::West => Direction::East,
        Direction::SouthWest => Direction::NorthEast,
        Direction::SouthEast => Direction::NorthWest,
    }
}

/// Generates a map containing eight test islands.
pub fn generate_test_map(radius: u32, seed: u64) -> ClionsMap {
    ClionsMap::try_new(radius, seed).unwrap()
}

/// Groups map cells by their island ID.
fn find_islands(map: &impl Map) -> HashMap<IslandId, Vec<Cell>> {
    let mut islands: HashMap<IslandId, Vec<Cell>> = HashMap::new();

    let center = Cell { q: 0, r: 0 };

    for cell in center.disc(map.radius()) {
        if let Some(Terrain::Island(id)) = map.terrain(cell) {
            islands.entry(id).or_default().push(cell);
        }
    }

    islands
}

/// Finds a path from the starting cell to each island using A*.
pub fn test_find_path(start: Cell, map: &ClionsMap) -> HashMap<IslandId, Vec<MovementStep>> {
    let islands = find_islands(map);

    let mut paths: HashMap<IslandId, Vec<MovementStep>> = HashMap::new();

    for (id, cells) in &islands {
        match find_path_astar_to_any(map, start, cells, 42, 0) {
            Some(path) => {
                let Some(last_step) = path.last() else {
                    println!("WARNING: Empty path for island {:?}", id);
                    continue;
                };

                let target = last_step.next_cell;

                assert!(
                    validate_path(map, &path, target, 42, 0),
                    "A* produced an invalid path for island {:?}",
                    id
                );

                assert!(
                    validate_path_order(&path),
                    "A* path is not ordered correctly for island {:?}",
                    id
                );

                paths.insert(*id, path);
            }

            None => {
                println!("WARNING: A* could not find a path to island {:?}", id);
            }
        }
    }

    paths
}

pub fn make_island_vitising_order(map: &ClionsMap, ship_position: Cell) -> Vec<(IslandId, Vec<MovementStep>)> {
    let islands = find_islands(map);

    let mut distances = Vec::new();

    for (id, cells) in &islands {
        let start = *cells.first().unwrap();
        let paths = test_find_path(start, &map);

        distances.push((*id, paths));
    }

    let importance = calculate_importance(&distances);

    let mut island_order: Vec<IslandId> = islands.keys().copied().collect();

    island_order.sort_by(|a, b| importance[b].total_cmp(&importance[a]));

    let mut visiting_order = Vec::new();

    let mut current_position = ship_position;
    let mut current_round = 0;

    for id in island_order {
        let target_cells = islands.get(&id).unwrap();

        let path = find_path_astar_to_any(map, current_position, target_cells, 42, current_round)
            .expect("Could not find path to island");

        let last_step = path.last().unwrap();

        current_position = last_step.next_cell;
        current_round += path.len() as u32;

        visiting_order.push((id, path));
    }

    visiting_order
}


fn calculate_importance(distances: &[(IslandId, HashMap<IslandId, Vec<MovementStep>>)]) -> HashMap<IslandId, f64> {
    let mut importance = HashMap::new();

    for (id, paths) in distances {
        let score: f64 = paths
            .values()
            .filter(|path| !path.is_empty())
            .map(|path| 1.0 / path.len() as f64)
            .sum();

        importance.insert(*id, score);
    }

    importance
}

/// Finds the shortest valid path using A* to a single target.
pub fn find_path_astar(
    map: &impl Map,
    start: Cell,
    target: Cell,
    seed: u64,
    start_round: u32,
) -> Option<Vec<MovementStep>> {
    find_path_astar_to_any(map, start, &[target], seed, start_round)
}

/// Finds the shortest valid path using A* to any of the given targets.
pub fn find_path_astar_to_any(
    map: &impl Map,
    start: Cell,
    targets: &[Cell],
    seed: u64,
    start_round: u32,
) -> Option<Vec<MovementStep>> {
    if start_round >= MAX_ROUNDS || targets.is_empty() {
        return None;
    }

    // Keep only targets belonging to the map.
    let targets: HashSet<Cell> = targets
        .iter()
        .copied()
        .filter(|cell| matches!(map.terrain(*cell), Some(Terrain::Island(_))))
        .collect();

    if targets.is_empty() {
        return None;
    }

    if targets.contains(&start) {
        return Some(Vec::new());
    }

    // State includes position and round because wind changes over time.
    type State = (i32, i32, u32);

    let start_state: State = (start.q, start.r, start_round);

    // Distance to the nearest target.
    // Hexagonal distance is an admissible heuristic.
    let heuristic = |cell: Cell| -> u32 { targets.iter().map(|target| cell.distance(*target)).min().unwrap_or(0) };

    // Priority: estimated total cost, current cost,
    // coordinates and round.
    let mut open_set = BinaryHeap::new();

    open_set.push(Reverse((heuristic(start), 0_u32, start.q, start.r, start_round)));

    // Best known cost to reach each state.
    let mut g_score: HashMap<State, u32> = HashMap::new();
    g_score.insert(start_state, 0);

    // Previous state and movement direction.
    let mut came_from: HashMap<State, (State, Direction)> = HashMap::new();

    while let Some(Reverse((_, cost, q, r, current_round))) = open_set.pop() {
        let current_state = (q, r, current_round);

        // Ignore outdated entries in the priority queue.
        if g_score.get(&current_state).copied() != Some(cost) {
            continue;
        }

        let current_cell = Cell { q, r };

        // Stop when any target cell is reached.
        if targets.contains(&current_cell) {
            let mut path = Vec::new();
            let mut state = current_state;

            // Reconstruct the path.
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
                    next_wind_direction: wind_at(seed, previous_state.2),
                });

                state = previous_state;
            }

            path.reverse();

            return Some(path);
        }

        // Do not expand states beyond the round limit.
        if current_round >= MAX_ROUNDS {
            continue;
        }

        let wind_direction = wind_at(seed, current_round);
        let forbidden_direction = opposite(wind_direction);

        for direction in DIRECTIONS {
            // Moving directly against the wind is forbidden.
            if direction == forbidden_direction {
                continue;
            }

            let next_cell = current_cell.neighbour(direction);

            let is_target = targets.contains(&next_cell);

            // Only Clear cells and target cells can be entered.
            let is_traversable = is_target || map.terrain(next_cell) == Some(Terrain::Clear);

            if !is_traversable {
                continue;
            }

            let next_round = current_round + 1;
            let next_cost = cost + 1;

            let next_state = (next_cell.q, next_cell.r, next_round);

            // Skip the state only if an equal or better
            // path has already been found.
            let previous_cost = g_score.get(&next_state).copied().unwrap_or(u32::MAX);

            if next_cost >= previous_cost {
                continue;
            }

            g_score.insert(next_state, next_cost);

            came_from.insert(next_state, (current_state, direction));

            let f_score = next_cost + heuristic(next_cell);

            open_set.push(Reverse((f_score, next_cost, next_cell.q, next_cell.r, next_round)));
        }
    }

    None
}

/// Checks whether every movement follows the terrain and wind rules.
pub fn validate_path(map: &impl Map, path: &[MovementStep], target: Cell, seed: u64, start_round: u32) -> bool {
    if path.is_empty() {
        return false;
    }

    if path.len() as u32 > MAX_ROUNDS.saturating_sub(start_round) {
        return false;
    }

    for (i, step) in path.iter().enumerate() {
        let round = start_round + i as u32;
        let wind = wind_at(seed, round);

        let expected_cell = step.current_cell.neighbour(step.movement_direction);

        let is_target = step.next_cell == target;

        let valid = expected_cell == step.next_cell
            && step.movement_direction != opposite(wind)
            && step.next_wind_direction == wind
            && (is_target && matches!(map.terrain(step.next_cell), Some(Terrain::Island(_)))
                || !is_target && map.terrain(step.next_cell) == Some(Terrain::Clear));

        if !valid {
            println!(
                "INVALID STEP at round {}: {:?} -> {:?}, direction {:?}, wind {:?}",
                round, step.current_cell, step.next_cell, step.movement_direction, wind
            );

            return false;
        }
    }

    if let Some(last_step) = path.last() {
        if last_step.next_cell != target {
            return false;
        }
    }

    true
}

/// Checks that consecutive movements are connected.
pub fn validate_path_order(path: &[MovementStep]) -> bool {
    if path.is_empty() {
        return false;
    }

    for pair in path.windows(2) {
        if pair[0].next_cell != pair[1].current_cell {
            println!("Broken path: {:?} != {:?}", pair[0].next_cell, pair[1].current_cell);

            return false;
        }
    }

    true
}
