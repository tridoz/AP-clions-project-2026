use crate::magi_system_2::results_personalities::PersonalityTrait;

#[derive(Debug, Clone)]
pub struct PersonalityTraits {
    pub aggression: f64,
    pub defensiveness: f64,
    pub risk_tolerance: f64,
    pub clue_seeking: f64,
    pub exploration: f64,
    pub territorial_control: f64,
    pub cooperation: f64,
    pub opportunism: f64,
    pub caution: f64,
    pub adaptability: f64,
}

impl PersonalityTraits {
    pub fn get(&self, trait_type: PersonalityTrait) -> f64 {
        match trait_type {
            PersonalityTrait::Aggression => self.aggression,
            PersonalityTrait::Defensiveness => self.defensiveness,
            PersonalityTrait::RiskTolerance => self.risk_tolerance,
            PersonalityTrait::ClueSeeking => self.clue_seeking,
            PersonalityTrait::Exploration => self.exploration,
            PersonalityTrait::TerritorialControl => self.territorial_control,
            PersonalityTrait::Cooperation => self.cooperation,
            PersonalityTrait::Opportunism => self.opportunism,
            PersonalityTrait::Caution => self.caution,
            PersonalityTrait::Adaptability => self.adaptability,
        }
    }

    pub fn values(&self) -> [(PersonalityTrait, f64); 10] {
        [
            (PersonalityTrait::Aggression, self.aggression),
            (PersonalityTrait::Defensiveness, self.defensiveness),
            (PersonalityTrait::RiskTolerance, self.risk_tolerance),
            (PersonalityTrait::ClueSeeking, self.clue_seeking),
            (PersonalityTrait::Exploration, self.exploration),
            (PersonalityTrait::TerritorialControl, self.territorial_control),
            (PersonalityTrait::Cooperation, self.cooperation),
            (PersonalityTrait::Opportunism, self.opportunism),
            (PersonalityTrait::Caution, self.caution),
            (PersonalityTrait::Adaptability, self.adaptability),
        ]
    }
}
