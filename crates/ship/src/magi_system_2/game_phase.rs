#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamePhase {
    GoToIsland,
    Moor,
    AskUntilDone,
    NextIsland,
    WaitForIsland,
    GoToTreasure,
    Declare,
}
