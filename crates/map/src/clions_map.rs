use std::cmp::max;
use std::collections::{HashMap, HashSet, VecDeque};

use geometry::{Cell, Map, MapError, Terrain};
use shared::{IslandId, Params, Seed};

use rand::{RngExt, SeedableRng};
use rand_chacha::ChaCha8Rng;

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct ClionsMap {
    radius: u32,
    starts: Vec<usize>,
    terrain: Vec<(Cell, Terrain)>,
}

impl ClionsMap {
    const DIRECTIONS: [(i32, i32); 6] = [
        (1, 0),  // East
        (1, -1), // NorthEast
        (0, -1), // NorthWest
        (-1, 0), // West
        (-1, 1), // SouthWest
        (0, 1),  // SouthEast
    ];

    const MAX_GENERATION_ATTEMPTS: usize = 10_000;

    /// Calculates the starting index of every q-column.
    fn start(radius: u32) -> Vec<usize> {
        let mut starts = Vec::new();
        let mut index = 0;
        let radius = radius as i32;

        for q in -radius..=radius {
            starts.push(index);

            let r_min = (-radius).max(-radius - q);
            let r_max = radius.min(radius - q);

            index += usize::try_from(r_max - r_min + 1).expect("Column length must be non-negative");
        }

        starts
    }

    /// Checks whether two cells in the terrain vector are duplicates.
    fn check_duplicates(terrain: &[(Cell, Terrain)]) -> bool {
        terrain.windows(2).any(|window| window[0].0 == window[1].0)
    }

    /// Checks whether any cell lies outside the map.
    fn check_out_of_map(terrain: &[(Cell, Terrain)], radius: u32) -> bool {
        terrain.iter().any(|(cell, _)| {
            cell.q.unsigned_abs() > radius || cell.r.unsigned_abs() > radius || cell.s().unsigned_abs() > radius
        })
    }

    /// Returns the index of a cell in the terrain vector.
    fn cell_index(&self, cell: Cell) -> usize {
        let Cell { q, r } = cell;

        let radius = i32::try_from(self.radius).expect("Map radius must fit in i32");

        let column = usize::try_from(q + radius).expect("Column index must be non-negative");

        let offset = usize::try_from(r - max(-radius, -radius - q)).expect("Cell offset must be non-negative");

        self.starts[column] + offset
    }

    /// Generates all cells belonging to a hexagonal map.
    fn generate_cells(radius: u32) -> Vec<Cell> {
        let radius = radius as i32;
        let mut cells = Vec::new();

        for q in -radius..=radius {
            let r_min = (-radius).max(-radius - q);
            let r_max = radius.min(radius - q);

            for r in r_min..=r_max {
                cells.push(Cell { q, r });
            }
        }

        cells
    }

    /// Returns true if the cell is one of the six map corners.
    fn is_corner(cell: Cell, radius: u32) -> bool {
        let radius = radius as i32;

        [
            Cell { q: radius, r: 0 },
            Cell { q: radius, r: -radius },
            Cell { q: 0, r: -radius },
            Cell { q: -radius, r: 0 },
            Cell { q: -radius, r: radius },
            Cell { q: 0, r: radius },
        ]
        .contains(&cell)
    }

    /// Returns a random index within a non-empty collection.
    fn random_index(rng: &mut ChaCha8Rng, len: usize) -> usize {
        rng.random_range(0..len)
    }

    /// Checks whether a cell touches an island other than
    /// the island currently being generated.
    fn touches_other_island(cell: Cell, terrain: &HashMap<Cell, Terrain>, current_group: &[Cell]) -> bool {
        Self::DIRECTIONS.iter().any(|(dq, dr)| {
            let neighbour = Cell {
                q: cell.q + dq,
                r: cell.r + dr,
            };

            matches!(terrain.get(&neighbour), Some(Terrain::Island(_))) && !current_group.contains(&neighbour)
        })
    }

    /// Generates a connected group of terrain cells.
    ///
    /// The group starts at a random available cell and expands
    /// through adjacent Clear cells.
    ///
    /// Islands cannot touch other islands.
    /// Map corners are always excluded.
    fn generate_group(
        cells: &[Cell],
        terrain: &mut HashMap<Cell, Terrain>,
        radius: u32,
        size: usize,
        group_terrain: Terrain,
        rng: &mut ChaCha8Rng,
    ) -> bool {
        let is_island = matches!(group_terrain, Terrain::Island(_));

        let mut available: Vec<Cell> = cells
            .iter()
            .copied()
            .filter(|cell| {
                matches!(terrain.get(cell), Some(Terrain::Clear))
                    && !Self::is_corner(*cell, radius)
                    && (!is_island || !Self::touches_other_island(*cell, terrain, &[]))
            })
            .collect();

        if available.len() < size {
            return false;
        }

        let start = available.swap_remove(Self::random_index(rng, available.len()));

        terrain.insert(start, group_terrain);

        let mut group = vec![start];

        while group.len() < size {
            let mut frontier = HashSet::new();

            for cell in &group {
                for (dq, dr) in Self::DIRECTIONS {
                    let neighbour = Cell {
                        q: cell.q + dq,
                        r: cell.r + dr,
                    };

                    if !matches!(terrain.get(&neighbour), Some(Terrain::Clear)) {
                        continue;
                    }

                    if Self::is_corner(neighbour, radius) {
                        continue;
                    }

                    if is_island && Self::touches_other_island(neighbour, terrain, &group) {
                        continue;
                    }

                    frontier.insert(neighbour);
                }
            }

            if frontier.is_empty() {
                return false;
            }

            let mut frontier: Vec<Cell> = frontier.into_iter().collect();

            // Sorting guarantees deterministic selection.
            frontier.sort_by_key(|cell| (cell.q, cell.r));

            let next = frontier.swap_remove(Self::random_index(rng, frontier.len()));

            terrain.insert(next, group_terrain);
            group.push(next);
        }

        true
    }

    /// Checks whether every Clear cell is reachable from every
    /// other Clear cell.
    ///
    /// Only Clear cells are considered traversable.
    fn clear_is_connected(cells: &[Cell], terrain: &HashMap<Cell, Terrain>) -> bool {
        let clear_cells: HashSet<Cell> = cells
            .iter()
            .copied()
            .filter(|cell| matches!(terrain.get(cell), Some(Terrain::Clear)))
            .collect();

        let Some(&start) = clear_cells.iter().next() else {
            return false;
        };

        let mut visited = HashSet::new();
        let mut queue = VecDeque::new();

        visited.insert(start);
        queue.push_back(start);

        while let Some(cell) = queue.pop_front() {
            for (dq, dr) in Self::DIRECTIONS {
                let neighbour = Cell {
                    q: cell.q + dq,
                    r: cell.r + dr,
                };

                if clear_cells.contains(&neighbour) && visited.insert(neighbour) {
                    queue.push_back(neighbour);
                }
            }
        }

        visited.len() == clear_cells.len()
    }

    /// Validates and constructs a map from generated cells.
    fn from_cells(radius: u32, cells: impl IntoIterator<Item = (Cell, Terrain)>) -> Result<Self, MapError> {
        if radius > (i32::MAX / 2) as u32 {
            return Err(MapError::ErrRadius);
        }

        let mut terrain: Vec<_> = cells.into_iter().collect();

        let expected_len = radius
            .checked_add(1)
            .and_then(|n| n.checked_mul(radius))
            .and_then(|n| n.checked_mul(3))
            .and_then(|n| n.checked_add(1))
            .ok_or(MapError::ErrRadius)? as usize;

        if terrain.len() != expected_len {
            return Err(MapError::ErrNumCell);
        }

        terrain.sort_by_key(|(cell, _)| (cell.q, cell.r));

        if Self::check_duplicates(&terrain) {
            return Err(MapError::ErrCellDup);
        }

        if Self::check_out_of_map(&terrain, radius) {
            return Err(MapError::ErrCellOut);
        }

        let starts = Self::start(radius);

        Ok(Self {
            radius,
            starts,
            terrain,
        })
    }

    /// Generates a deterministic, connected archipelago.
    ///
    /// The same radius and seed always produce the same map.
    ///
    /// Islands cannot touch each other.
    /// The six map corners are always Clear.
    pub fn try_new(radius: u32, seed: Seed) -> Result<Self, MapError> {
        if radius > (i32::MAX / 2) as u32 {
            return Err(MapError::ErrRadius);
        }

        let params = Params::default().with_archipelago_radius(radius);

        let cells = Self::generate_cells(radius);

        let mut rng = ChaCha8Rng::seed_from_u64(seed);

        let island_difference = u32::from(params.island_count).abs_diff(radius);

        for _ in 0..Self::MAX_GENERATION_ATTEMPTS {
            // Initially, every cell is open water.
            let mut terrain: HashMap<Cell, Terrain> =
                cells.iter().copied().map(|cell| (cell, Terrain::Clear)).collect();

            let mut valid = true;

            // Generate islands.
            for island in 0..params.island_count {
                let island_size = (rng.random::<u32>() % island_difference.max(1)) + 2;

                if !Self::generate_group(
                    &cells,
                    &mut terrain,
                    radius,
                    island_size as usize,
                    Terrain::Island(IslandId(island)),
                    &mut rng,
                ) {
                    valid = false;
                    break;
                }
            }

            if !valid {
                continue;
            }

            // Generate individual rocks.
            for _ in 0..params.rock_count {
                let mut available: Vec<Cell> = cells
                    .iter()
                    .copied()
                    .filter(|cell| matches!(terrain.get(cell), Some(Terrain::Clear)) && !Self::is_corner(*cell, radius))
                    .collect();

                if available.is_empty() {
                    valid = false;
                    break;
                }

                let cell = available.swap_remove(Self::random_index(&mut rng, available.len()));

                terrain.insert(cell, Terrain::Rock);
            }

            if !valid {
                continue;
            }

            // Generate cliff groups.
            for _ in 0..params.cliff_count {
                let cliff_size = (rng.random::<u32>() % 4 + 2) as usize;

                if !Self::generate_group(&cells, &mut terrain, radius, cliff_size, Terrain::Cliff, &mut rng) {
                    valid = false;
                    break;
                }
            }

            if !valid {
                continue;
            }

            // Ensure every Clear cell is reachable.
            if !Self::clear_is_connected(&cells, &terrain) {
                continue;
            }

            // Explicitly verify that all six corners are Clear.
            let corners = [
                Cell { q: radius as i32, r: 0 },
                Cell {
                    q: radius as i32,
                    r: -(radius as i32),
                },
                Cell {
                    q: 0,
                    r: -(radius as i32),
                },
                Cell {
                    q: -(radius as i32),
                    r: 0,
                },
                Cell {
                    q: -(radius as i32),
                    r: radius as i32,
                },
                Cell { q: 0, r: radius as i32 },
            ];

            if corners
                .iter()
                .any(|cell| !matches!(terrain.get(cell), Some(Terrain::Clear)))
            {
                continue;
            }

            // Convert the generated map into an ordered vector.
            let generated_cells = cells.iter().copied().map(|cell| (cell, terrain[&cell]));

            return Self::from_cells(radius, generated_cells);
        }

        Err(MapError::ErrNumCell)
    }

    pub fn try_new_cells(radius: u32, cells: impl IntoIterator<Item = (Cell, Terrain)>) -> Result<Self, MapError> {
        if radius > (i32::MAX / 2) as u32 {
            // prevents overflow in start(), where operations like R - q can reach 2 * R
            return Err(MapError::ErrRadius);
        }

        let mut terrain: Vec<_> = cells.into_iter().collect();
        //the formula for the expected len is: (3 * radius * (radius + 1) + 1) as usize;
        let expected_len = radius
            .checked_add(1)
            .and_then(|n| n.checked_mul(radius))
            .and_then(|n| n.checked_mul(3))
            .and_then(|n| n.checked_add(1))
            .ok_or(MapError::ErrRadius)? as usize;

        if terrain.len() != expected_len {
            return Err(MapError::ErrNumCell);
        }

        terrain.sort_by_key(|(cell, _)| (cell.q, cell.r));

        if Self::check_duplicates(&terrain) {
            return Err(MapError::ErrCellDup);
        }

        if Self::check_out_of_map(&terrain, radius) {
            return Err(MapError::ErrCellOut);
        }

        let starts = Self::start(radius);

        Ok(Self {
            radius,
            starts,
            terrain,
        })
    }
}

impl Map for ClionsMap {
    /// Returns the map's radius in hexagonal cell steps from the origin.
    fn radius(&self) -> u32 {
        self.radius
    }

    /// Returns the terrain at `cell`, or None when outside the map.
    fn terrain(&self, cell: Cell) -> Option<Terrain> {
        if !self.contains(cell) {
            return None;
        }

        let index = self.cell_index(cell);

        Some(self.terrain[index].1)
    }

    /// Iterates over all water cells (Clear and Rock).
    ///
    /// Cells are yielded in ascending order by q, then r.
    fn water_cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.terrain
            .iter()
            .filter(|(_, terrain)| terrain.is_water())
            .map(|(cell, _)| *cell)
    }

    /// Iterates over all cells whose terrain is Clear.
    ///
    /// Cells are yielded in ascending order by q, then r.
    fn clear_cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.terrain
            .iter()
            .filter(|(_, terrain)| matches!(terrain, Terrain::Clear))
            .map(|(cell, _)| *cell)
    }
}

#[cfg(test)]

mod tests {
    use crate::path_finding::test_find_path;

    use super::*;

    #[test]
    fn test_map_correctness() {
        for i in 0..100 {
            let map = ClionsMap::try_new(12, i).unwrap();

            let paths = test_find_path(map.corners()[0], &map);

            if paths.len() != 8 {
                panic!("ERROR: seed {} => Expected 8 paths, but found {}", i, paths.len());
            }

            if !map
                .corners()
                .iter()
                .all(|&cell| map.terrain(cell) == Some(Terrain::Clear))
            {
                panic!("ERROR: seed {} => Not all map corners are Clear", i);
            }
        }
    }
}
