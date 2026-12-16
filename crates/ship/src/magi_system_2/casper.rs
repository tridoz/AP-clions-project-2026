use std::collections::HashMap;

use crate::magi_system_2::decision::ActionType;
use crate::magi_system_2::magi::Magi;
use crate::magi_system_2::personality::PersonalityTraits;
use crate::magi_system_2::results_personalities::{ActionPersonalityMap, PersonalityTrait};

/// Creates and configures the Casper MAGI agent.
///
/// Casper represents the defensive personality of the MAGI system.
/// Its configuration prioritizes survival, caution, and cooperation,
/// while assigning relatively low importance to aggression,
/// risk tolerance, and opportunistic behaviour.
///
/// The action personality map defines the contribution of each personality
/// trait to the evaluation of individual actions. These weights allow
/// Casper to favour decisions consistent with its defensive strategy.
///
/// # Returns
///
/// A fully initialized `Magi` instance configured with Casper's personality
/// traits and action-specific evaluation weights.
pub fn create_casper() -> Magi {
    // Define Casper's defensive personality profile.
    let personality = PersonalityTraits {
        aggression: 0.15,
        defensiveness: 1.0,
        risk_tolerance: 0.1,
        clue_seeking: 0.75,
        exploration: 0.35,
        territorial_control: 0.7,
        cooperation: 0.8,
        opportunism: 0.3,
        caution: 1.0,
        adaptability: 0.75,
    };

    // Associate each action with the personality traits relevant to its evaluation.
    let mut weights = HashMap::new();

    // Movement prioritizes defensiveness and caution, while also considering
    // risk tolerance and adaptability.
    weights.insert(
        ActionType::Move,
        HashMap::from([
            (PersonalityTrait::Defensiveness, 1.2),
            (PersonalityTrait::Caution, 1.5),
            (PersonalityTrait::RiskTolerance, 0.8),
            (PersonalityTrait::Adaptability, 0.8),
        ]),
    );

    // Mooring balances clue gathering with defensive and cautious behaviour.
    weights.insert(
        ActionType::Moor,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.0),
            (PersonalityTrait::Caution, 1.0),
            (PersonalityTrait::Defensiveness, 0.8),
        ]),
    );

    // Asking for clues strongly favours information gathering,
    // with an additional contribution from caution.
    weights.insert(
        ActionType::AskClue,
        HashMap::from([(PersonalityTrait::ClueSeeking, 1.5), (PersonalityTrait::Caution, 0.8)]),
    );

    // Bombardment is evaluated primarily through caution and defensiveness,
    // with reduced emphasis on aggression and risk tolerance.
    weights.insert(
        ActionType::Bombard,
        HashMap::from([
            (PersonalityTrait::Aggression, 0.5),
            (PersonalityTrait::Defensiveness, 1.0),
            (PersonalityTrait::Caution, 1.5),
            (PersonalityTrait::RiskTolerance, 0.5),
        ]),
    );

    // Treasure declaration emphasizes clue-seeking and caution,
    // while also considering adaptability.
    weights.insert(
        ActionType::Declare,
        HashMap::from([
            (PersonalityTrait::ClueSeeking, 1.0),
            (PersonalityTrait::Caution, 1.0),
            (PersonalityTrait::Adaptability, 0.8),
        ]),
    );

    // Holding strongly prioritizes defensiveness and caution,
    // with a limited contribution from risk tolerance.
    weights.insert(
        ActionType::Hold,
        HashMap::from([
            (PersonalityTrait::Defensiveness, 1.5),
            (PersonalityTrait::Caution, 1.5),
            (PersonalityTrait::RiskTolerance, 0.5),
        ]),
    );

    // Combine the action-specific weights into the personality map.
    let action_map = ActionPersonalityMap { weights };

    // Construct Casper with its personality and action evaluation weights.
    Magi::new(personality, action_map)
}
