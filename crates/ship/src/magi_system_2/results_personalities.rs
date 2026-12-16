use std::collections::HashMap;

use crate::magi_system_2::decision::ActionType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PersonalityTrait {
    Aggression,
    Defensiveness,
    RiskTolerance,
    ClueSeeking,
    Exploration,
    TerritorialControl,
    Cooperation,
    Opportunism,
    Caution,
    Adaptability,
}

#[derive(Debug, Clone)]
pub struct ActionPersonalityMap {
    pub weights: HashMap<ActionType, HashMap<PersonalityTrait, f64>>,
}
