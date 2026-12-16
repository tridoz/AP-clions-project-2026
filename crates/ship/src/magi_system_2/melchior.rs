use std::collections::HashMap;

use crate::magi_system_2::decision::ActionType;
use crate::magi_system_2::magi::Magi;
use crate::magi_system_2::personality::PersonalityTraits;
use crate::magi_system_2::results_personalities::{ActionPersonalityMap, PersonalityTrait};

/// Creates and configures Melchior, the aggressive MAGI agent.
///
/// Melchior prioritizes aggressive actions, accepts high levels of risk,
/// and strongly favors opportunistic decisions. Its personality encourages
/// exploration, territorial control, and offensive interactions while
/// assigning relatively low importance to caution, defensiveness, and
/// cooperation.
///
/// Each action is evaluated using a specific set of personality weights.
/// These weights determine how strongly individual personality traits
/// influence the score of each action.
///
/// # Returns
///
/// A `Magi` instance configured with Melchior's personality traits
/// and action-specific evaluation weights.
pub fn create_melchior() -> Magi {
    let personality = PersonalityTraits {
        aggression: 1.0,
        defensiveness: 0.2,
        risk_tolerance: 0.95,
        clue_seeking: 0.65,
        exploration: 0.7,
        territorial_control: 0.9,
        cooperation: 0.2,
        opportunism: 0.95,
        caution: 0.15,
        adaptability: 0.7,
    };

    let mut weights = HashMap::new();

    // Movement emphasizes aggression, risk tolerance, and exploration.
    // Territorial control and opportunism also contribute significantly.
    weights.insert(
        ActionType::Move,
        HashMap::from([
            (PersonalityTrait::Aggression, 1.0),
            (PersonalityTrait::RiskTolerance, 1.0),
            (PersonalityTrait::Exploration, 1.0),
            (PersonalityTrait::TerritorialControl, 0.8),
            (PersonalityTrait::Opportunism, 0.8),
        ]),
    );

    // Mooring favors clue discovery and exploration opportunities.
    weights.insert(
        ActionType::Moor,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.0),
            (PersonalityTrait::Exploration, 0.8),
            (PersonalityTrait::Opportunism, 0.8),
        ]),
    );

    // Asking for clues prioritizes information gathering,
    // with a secondary contribution from opportunism.
    weights.insert(
        ActionType::AskClue,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.0),
            (PersonalityTrait::Opportunism, 0.5),
        ]),
    );

    // Bombardment strongly favors aggression and opportunism.
    // Risk tolerance and territorial control also contribute,
    // while caution has a smaller influence.
    weights.insert(
        ActionType::Bombard,
        HashMap::from([
            (PersonalityTrait::Aggression, 1.5),
            (PersonalityTrait::RiskTolerance, 1.0),
            (PersonalityTrait::Opportunism, 1.5),
            (PersonalityTrait::TerritorialControl, 1.0),
            (PersonalityTrait::Caution, 0.5),
        ]),
    );

    // Declaring victory is evaluated primarily through clue seeking,
    // with an additional contribution from opportunism.
    weights.insert(
        ActionType::Declare,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.0),
            (PersonalityTrait::Opportunism, 0.5),
        ]),
    );

    // Holding position is influenced by defensiveness and caution.
    weights.insert(
        ActionType::Hold,
        HashMap::from([(PersonalityTrait::Defensiveness, 0.5), (PersonalityTrait::Caution, 1.0)]),
    );

    let action_map = ActionPersonalityMap { weights };

    Magi::new(personality, action_map)
}
