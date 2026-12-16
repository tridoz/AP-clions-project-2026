use crate::magi_system_2::candidate::Target;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActionType {
    Move,
    Moor,
    AskClue,
    Bombard,
    Hold,
    Declare,
}

#[derive(Debug, Clone)]
pub struct FinalDecision {
    pub action: ActionType,
    pub target: Option<Target>,
}
