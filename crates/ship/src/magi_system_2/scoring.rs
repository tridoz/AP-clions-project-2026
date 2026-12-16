use std::collections::HashMap;

use crate::magi_system_2::candidate::Candidate;
use crate::magi_system_2::decision::ActionType;
use crate::magi_system_2::personality::PersonalityTraits;
use crate::magi_system_2::results_personalities::{ActionPersonalityMap, PersonalityTrait};

/// A candidate action paired with its overall evaluation score.
///
/// The score represents the suitability of the candidate according to
/// the scoring criteria applied by the MAGI system.
#[derive(Debug, Clone)]
pub struct ScoredCandidate {
    /// Candidate action being evaluated.
    pub candidate: Candidate,

    /// Overall score assigned to the candidate.
    pub score: f64,
}

/// Contextual evaluation of personality traits.
///
/// Each value represents how suitable the current situation is for
/// expressing a particular personality trait. Values are stored
/// independently for each trait and are constrained to the range
/// `[0.0, 1.0]`.
#[derive(Debug, Clone)]
pub struct ContextualValues {
    /// Contextual suitability values indexed by personality trait.
    pub values: HashMap<PersonalityTrait, f64>,
}

impl ContextualValues {
    /// Creates an empty collection of contextual values.
    ///
    /// Traits that have not been explicitly assigned a value are treated
    /// as having a contextual value of `0.0`.
    ///
    /// # Returns
    ///
    /// A new `ContextualValues` instance with no stored entries.
    pub fn new() -> Self {
        Self { values: HashMap::new() }
    }

    /// Assigns a contextual value to a personality trait.
    ///
    /// Finite values are clamped to the range `[0.0, 1.0]`.
    /// Non-finite values are replaced with `0.0`.
    ///
    /// # Parameters
    ///
    /// - `trait_type`: Personality trait whose contextual value is updated.
    /// - `value`: Raw contextual suitability value.
    pub fn set(&mut self, trait_type: PersonalityTrait, value: f64) {
        self.values
            .insert(trait_type, if value.is_finite() { value.clamp(0.0, 1.0) } else { 0.0 });
    }

    /// Retrieves the contextual value associated with a personality trait.
    ///
    /// # Parameters
    ///
    /// - `trait_type`: Personality trait to look up.
    ///
    /// # Returns
    ///
    /// The stored contextual value, or `0.0` if the trait has no entry.
    pub fn get(&self, trait_type: PersonalityTrait) -> f64 {
        self.values.get(&trait_type).copied().unwrap_or(0.0)
    }
}

impl Default for ContextualValues {
    /// Creates an empty collection of contextual values.
    ///
    /// This is equivalent to calling [`ContextualValues::new`].
    fn default() -> Self {
        Self::new()
    }
}

impl ScoredCandidate {
    /// Creates a scored candidate with a normalized score.
    ///
    /// Finite scores are clamped to the range `[0.0, 1.0]`.
    /// Non-finite scores are replaced with `0.0`.
    ///
    /// # Parameters
    ///
    /// - `candidate`: Candidate action to associate with the score.
    /// - `score`: Raw score assigned to the candidate.
    ///
    /// # Returns
    ///
    /// A new `ScoredCandidate` containing the supplied candidate
    /// and its normalized score.
    pub fn new(candidate: Candidate, score: f64) -> Self {
        Self {
            candidate,
            score: if score.is_finite() { score.clamp(0.0, 1.0) } else { 0.0 },
        }
    }
}

/// Calculates a detailed personality-based score for an action.
///
/// The evaluation combines two independent factors:
///
/// - Personality preferences determine how strongly a MAGI values
///   each personality trait.
/// - Contextual values determine how suitable the current situation
///   is for expressing each trait.
///
/// For every trait associated with the action, its contribution is
/// calculated using the product of its personality preference,
/// contextual value, and action-specific weight.
///
/// The final score is the weighted average of contextual values,
/// normalized by the sum of the effective weights.
///
/// Traits with invalid or non-positive action weights or personality
/// preferences are excluded from the calculation. The resulting
/// contributions are sorted in ascending order by normalized contribution.
///
/// # Parameters
///
/// - `action`: Action type being evaluated.
/// - `personality`: Personality preferences of the MAGI performing the evaluation.
/// - `context`: Contextual suitability values for the current situation.
/// - `personality_map`: Mapping between action types and their personality weights.
///
/// # Returns
///
/// A [`DetailedScore`] containing the normalized score, total effective
/// weight, and individual trait contributions. If the action has no
/// associated weights or no valid effective weights remain, an empty
/// contribution list and a score of `0.0` are returned.
pub fn calculate_detailed_score(
    action: ActionType,
    personality: &PersonalityTraits,
    context: &ContextualValues,
    personality_map: &ActionPersonalityMap,
) -> DetailedScore {
    let Some(action_weights) = personality_map.weights.get(&action) else {
        return DetailedScore {
            score: 0.0,
            total_weight: 0.0,
            contributions: Vec::new(),
        };
    };

    let mut weighted_sum = 0.0;
    let mut total_weight = 0.0;

    let mut contributions = Vec::new();

    for (trait_type, action_weight) in action_weights {
        if !action_weight.is_finite() || *action_weight <= 0.0 {
            continue;
        }

        let preference = personality.get(*trait_type);

        if !preference.is_finite() || preference <= 0.0 {
            continue;
        }

        let contextual_value = context.get(*trait_type);
        let weight = action_weight * preference;
        let weighted_value = contextual_value * weight;

        weighted_sum += weighted_value;
        total_weight += weight;

        contributions.push(TraitContribution {
            trait_type: *trait_type,
            preference,
            contextual_value,
            action_weight: *action_weight,
            weighted_value,
            normalized_contribution: 0.0,
        });
    }

    if total_weight <= 0.0 || !total_weight.is_finite() {
        return DetailedScore {
            score: 0.0,
            total_weight: 0.0,
            contributions: Vec::new(),
        };
    }

    let score = (weighted_sum / total_weight).clamp(0.0, 1.0);

    for contribution in &mut contributions {
        contribution.normalized_contribution = contribution.weighted_value / total_weight;
    }

    contributions.sort_by(|a, b| b.normalized_contribution.total_cmp(&a.normalized_contribution));

    DetailedScore {
        score,
        total_weight,
        contributions,
    }
}

/// Calculates the personality-based score of an action.
///
/// This function provides a simplified interface to the detailed scoring
/// system. It delegates the evaluation to [`calculate_detailed_score`]
/// and returns only the resulting overall score.
///
/// # Parameters
///
/// - `action`: Action type being evaluated.
/// - `personality`: Personality preferences of the MAGI performing the evaluation.
/// - `context`: Contextual suitability values for the current situation.
/// - `personality_map`: Mapping between action types and their personality weights.
///
/// # Returns
///
/// The normalized score of the action, in the range `[0.0, 1.0]`.
pub fn calculate_score(
    action: ActionType,
    personality: &PersonalityTraits,
    context: &ContextualValues,
    personality_map: &ActionPersonalityMap,
) -> f64 {
    calculate_detailed_score(action, personality, context, personality_map).score
}

/// Describes the contribution of a single personality trait to an action score.
///
/// This structure retains the intermediate values used during the
/// personality-based evaluation, making it possible to inspect how
/// each trait influences the final result.
#[derive(Debug, Clone)]
pub struct TraitContribution {
    /// Personality trait associated with this contribution.
    pub trait_type: PersonalityTrait,

    /// MAGI preference value for this personality trait.
    pub preference: f64,

    /// Contextual suitability value of the trait.
    pub contextual_value: f64,

    /// Weight assigned to the trait for the evaluated action.
    pub action_weight: f64,

    /// Contribution before normalization, calculated as the contextual
    /// value multiplied by the effective weight.
    pub weighted_value: f64,

    /// Contribution normalized by the total effective weight.
    pub normalized_contribution: f64,
}

/// Contains the complete result of a personality-based action evaluation.
///
/// In addition to the overall score, this structure exposes the total
/// effective weight and the individual contributions of the personality
/// traits involved in the calculation.
#[derive(Debug, Clone)]
pub struct DetailedScore {
    /// Final normalized score of the evaluated action.
    pub score: f64,

    /// Sum of the effective weights used in the evaluation.
    pub total_weight: f64,

    /// Individual personality trait contributions, sorted by normalized
    /// contribution in descending order.
    pub contributions: Vec<TraitContribution>,
}

/// A candidate action paired with its detailed personality evaluation.
///
/// Unlike [`ScoredCandidate`], this structure retains the complete
/// [`DetailedScore`], including the individual trait contributions.
#[derive(Debug, Clone)]
pub struct DetailedScoredCandidate {
    /// Candidate action being evaluated.
    pub candidate: Candidate,

    /// Complete personality-based evaluation of the candidate.
    pub score: DetailedScore,
}
