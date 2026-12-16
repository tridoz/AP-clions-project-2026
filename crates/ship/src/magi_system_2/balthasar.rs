use std::collections::HashMap;

use crate::magi_system_2::decision::ActionType;
use crate::magi_system_2::magi::Magi;
use crate::magi_system_2::personality::PersonalityTraits;
use crate::magi_system_2::results_personalities::{ActionPersonalityMap, PersonalityTrait};

/// Creates and configures the Balthasar MAGI agent.
///
/// Balthasar represents the neutral and adaptive personality of the MAGI
/// system. Its personality configuration emphasizes clue gathering,
/// exploration, cooperation, and adaptability.
///
/// The action personality map defines how strongly each personality trait
/// contributes to the evaluation of each available action. These weights
/// allow Balthasar to evaluate actions according to its own behavioural
/// preferences while using the shared contextual evaluations.
///
/// # Returns
///
/// A fully initialized `Magi` instance configured with Balthasar's
/// personality traits and action-specific weights.
pub fn create_balthasar() -> Magi {
    // Define Balthasar's personality traits.
    let personality = PersonalityTraits {
        aggression: 0.5,
        defensiveness: 0.5,
        risk_tolerance: 0.5,
        clue_seeking: 0.85,
        exploration: 0.75,
        territorial_control: 0.5,
        cooperation: 0.75,
        opportunism: 0.65,
        caution: 0.65,
        adaptability: 1.0,
    };

    // Associate each action with the personality traits relevant to its evaluation.
    let mut weights = HashMap::new();

    // Movement prioritizes exploration and adaptability while retaining
    // moderate caution and risk tolerance.
    weights.insert(
        ActionType::Move,
        HashMap::from([
            (PersonalityTrait::Exploration, 1.0),
            (PersonalityTrait::Adaptability, 1.2),
            (PersonalityTrait::Caution, 0.8),
            (PersonalityTrait::RiskTolerance, 0.7),
        ]),
    );

    // Mooring emphasizes clue gathering and exploration.
    weights.insert(
        ActionType::Moor,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.2),
            (PersonalityTrait::Exploration, 1.0),
            (PersonalityTrait::Adaptability, 0.8),
        ]),
    );

    // Asking for clues strongly favours clue-seeking behaviour.
    weights.insert(
        ActionType::AskClue,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.5),
            (PersonalityTrait::Adaptability, 0.8),
        ]),
    );

    // Bombardment balances opportunism and caution with a moderate
    // contribution from aggression and risk tolerance.
    weights.insert(
        ActionType::Bombard,
        HashMap::from([
            (PersonalityTrait::Aggression, 0.8),
            (PersonalityTrait::Opportunism, 1.0),
            (PersonalityTrait::Caution, 1.2),
            (PersonalityTrait::RiskTolerance, 0.7),
        ]),
    );

    // Treasure declaration is evaluated through clue-seeking,
    // adaptability, and caution.
    weights.insert(
        ActionType::Declare,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.0),
            (PersonalityTrait::Adaptability, 1.0),
            (PersonalityTrait::Caution, 0.8),
        ]),
    );

    // Holding prioritizes caution and defensiveness.
    weights.insert(
        ActionType::Hold,
        HashMap::from([
            (PersonalityTrait::Defensiveness, 0.8),
            (PersonalityTrait::Caution, 1.0),
            (PersonalityTrait::Adaptability, 0.5),
        ]),
    );

    // Combine the action-specific weights into the personality map.
    let action_map = ActionPersonalityMap { weights };

    // Construct Balthasar with its personality and action evaluation weights.
    Magi::new(personality, action_map)
}
