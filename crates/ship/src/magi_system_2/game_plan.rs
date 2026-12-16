use geometry::Cell;
use shared::IslandId;

use crate::magi_system_2::game_phase::GamePhase;
use crate::magi_system_2::pathfinding::MovementStep;

/// Stores the strategic plan followed by the ship during the game.
///
/// The plan tracks the current game phase, the intended island visiting order,
/// the island currently being visited, and the movement paths used to reach
/// the next island or the treasure.
#[derive(Debug, Clone)]
pub struct GamePlan {
    /// Current phase of the ship's strategic plan.
    pub phase: GamePhase,

    /// Ordered list of islands the ship intends to visit.
    ///
    /// The order can be modified when an island must be deferred.
    pub island_order: Vec<IslandId>,

    /// Island currently selected as the ship's destination.
    ///
    /// This is `None` when no island is currently selected or when the plan
    /// has switched to treasure navigation.
    pub current_island: Option<IslandId>,

    /// Movement steps forming the path towards the current island.
    pub current_path: Vec<MovementStep>,

    /// Movement steps forming the path towards the treasure.
    pub treasure_path: Vec<MovementStep>,
}

impl GamePlan {
    /// Creates a new game plan using the supplied island visiting order.
    ///
    /// The plan starts in the `GoToIsland` phase, without a selected island
    /// or any precomputed movement paths.
    ///
    /// # Parameters
    ///
    /// - `island_order`: Initial ordered list of islands to visit.
    ///
    /// # Returns
    ///
    /// A newly initialized `GamePlan`.
    pub fn new(island_order: Vec<IslandId>) -> Self {
        Self {
            phase: GamePhase::GoToIsland,
            island_order,
            current_island: None,
            current_path: Vec::new(),
            treasure_path: Vec::new(),
        }
    }

    /// Selects the first island in the visiting order that has not been visited.
    ///
    /// The selected island becomes the current destination, the existing
    /// island path is cleared, and the plan enters the `GoToIsland` phase.
    ///
    /// If every island in the visiting order has already been visited,
    /// the current island is cleared and the method returns `false`.
    ///
    /// # Parameters
    ///
    /// - `visited_islands`: Islands that have already been visited.
    ///
    /// # Returns
    ///
    /// `true` if an unvisited island was selected, or `false` if no such
    /// island remains.
    pub fn select_next_island(&mut self, visited_islands: &[IslandId]) -> bool {
        let next_island = self
            .island_order
            .iter()
            .find(|island| !visited_islands.contains(island))
            .copied();

        match next_island {
            Some(island) => {
                self.current_island = Some(island);
                self.current_path.clear();
                self.phase = GamePhase::GoToIsland;
                true
            }

            None => {
                self.current_island = None;
                self.current_path.clear();
                false
            }
        }
    }

    /// Updates the plan after successfully mooring at an island.
    ///
    /// The specified island becomes the current island, its movement path
    /// is cleared, and the plan enters the `AskUntilDone` phase.
    ///
    /// # Parameters
    ///
    /// - `island`: Identifier of the island where the ship successfully moored.
    pub fn on_moored(&mut self, island: IslandId) {
        self.current_island = Some(island);
        self.current_path.clear();
        self.phase = GamePhase::AskUntilDone;
    }

    /// Updates the plan after completing an island visit.
    ///
    /// The specified island remains recorded as the current island,
    /// its movement path is cleared, and the plan advances to the
    /// `NextIsland` phase.
    ///
    /// # Parameters
    ///
    /// - `island`: Identifier of the island whose clues have been exhausted.
    pub fn on_island_completed(&mut self, island: IslandId) {
        self.current_island = Some(island);
        self.current_path.clear();
        self.phase = GamePhase::NextIsland;
    }

    /// Switches the strategic objective from island exploration to treasure search.
    ///
    /// The current island is deselected, both movement paths are cleared,
    /// and the plan enters the `GoToTreasure` phase.
    pub fn start_treasure_search(&mut self) {
        self.current_island = None;
        self.current_path.clear();
        self.treasure_path.clear();
        self.phase = GamePhase::GoToTreasure;
    }

    /// Replaces the movement path towards the currently selected island.
    ///
    /// # Parameters
    ///
    /// - `path`: New sequence of movement steps towards the current island.
    pub fn set_current_path(&mut self, path: Vec<MovementStep>) {
        self.current_path = path;
    }

    /// Replaces the movement path towards the treasure.
    ///
    /// # Parameters
    ///
    /// - `path`: New sequence of movement steps towards the treasure.
    pub fn set_treasure_path(&mut self, path: Vec<MovementStep>) {
        self.treasure_path = path;
    }

    /// Clears both stored movement paths.
    ///
    /// This is useful when the current strategic objective changes or
    /// when a previously computed path is no longer valid.
    pub fn clear_paths(&mut self) {
        self.current_path.clear();
        self.treasure_path.clear();
    }

    /// Returns the next cell along the path associated with the current phase.
    ///
    /// During `GoToIsland`, the first step of the current island path is used.
    /// During `GoToTreasure`, the first step of the treasure path is used.
    /// All other phases have no active movement destination.
    ///
    /// # Returns
    ///
    /// The destination cell of the first movement step, or `None` if the
    /// current phase does not involve navigation or the corresponding
    /// path is empty.
    pub fn next_cell(&self) -> Option<Cell> {
        match self.phase {
            GamePhase::GoToIsland => self.current_path.first().map(|step| step.next_cell),

            GamePhase::GoToTreasure => self.treasure_path.first().map(|step| step.next_cell),

            _ => None,
        }
    }

    /// Moves an island to the end of the visiting order.
    ///
    /// If the island exists in the current order, it is removed from its
    /// original position and appended to the end. The current island is
    /// then cleared, all movement paths are reset, and the plan advances
    /// to the `NextIsland` phase.
    ///
    /// This allows the ship to postpone an island without permanently
    /// removing it from its exploration plan.
    ///
    /// # Parameters
    ///
    /// - `island`: Identifier of the island to defer.
    pub fn defer_island(&mut self, island: IslandId) {
        if let Some(index) = self.island_order.iter().position(|&id| id == island) {
            self.island_order.remove(index);
            self.island_order.push(island);
        }

        self.current_island = None;
        self.phase = GamePhase::NextIsland;
        self.clear_paths();
    }

    /// Selects the first island that is neither visited nor currently unavailable.
    ///
    /// Islands are examined in their existing visiting order. If a suitable
    /// island is found, it becomes the current destination, the plan enters
    /// the `GoToIsland` phase, and both movement paths are cleared.
    ///
    /// If no suitable island exists, the current island is cleared and
    /// the method returns `false`. The current phase is otherwise left unchanged.
    ///
    /// # Parameters
    ///
    /// - `visited_islands`: Islands that have already been visited.
    /// - `unavailable_islands`: Islands that cannot currently be selected.
    ///
    /// # Returns
    ///
    /// `true` if an available island was selected, or `false` if no eligible
    /// island remains.
    pub fn select_next_available_island(
        &mut self,
        visited_islands: &[IslandId],
        unavailable_islands: &[IslandId],
    ) -> bool {
        let Some(island) = self
            .island_order
            .iter()
            .copied()
            .find(|island| !visited_islands.contains(island) && !unavailable_islands.contains(island))
        else {
            self.current_island = None;
            return false;
        };

        self.current_island = Some(island);
        self.phase = GamePhase::GoToIsland;
        self.clear_paths();

        true
    }
}
