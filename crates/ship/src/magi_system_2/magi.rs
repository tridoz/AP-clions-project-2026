use crate::magi_system_2::candidate::Candidate;
use crate::magi_system_2::game_analysis::GameAnalysis;
use crate::magi_system_2::personality::PersonalityTraits;
use crate::magi_system_2::results_personalities::ActionPersonalityMap;
use crate::magi_system_2::scoring::{
    ContextualValues, DetailedScoredCandidate, ScoredCandidate, calculate_detailed_score, calculate_score,
};

/// Represents one MAGI agent and its individual decision-making configuration.
///
/// Each MAGI evaluates the legal actions available to the ship according to
/// its personality traits and the personality weights assigned to each action.
#[derive(Debug, Clone)]
pub struct Magi {
    /// Personality traits that influence how this MAGI evaluates actions.
    pub personality: PersonalityTraits,

    /// Mapping between action types and their personality-specific weights.
    pub action_map: ActionPersonalityMap,
}

impl Magi {
    /// Creates a MAGI agent with the specified personality and action weights.
    ///
    /// # Parameters
    ///
    /// - `personality`: Personality traits used during candidate evaluation.
    /// - `action_map`: Action-specific personality weights.
    ///
    /// # Returns
    ///
    /// A newly initialized `Magi` instance.
    pub fn new(personality: PersonalityTraits, action_map: ActionPersonalityMap) -> Self {
        Self {
            personality,
            action_map,
        }
    }

    /// Evaluates every legal candidate and returns its score.
    ///
    /// The evaluation uses the contextual values supplied for each candidate
    /// and this MAGI's personality configuration. Detailed scoring information
    /// is calculated internally but discarded in the returned results.
    ///
    /// Contextual values are calculated externally so that all MAGI agents
    /// can evaluate candidates using the same game-state information.
    ///
    /// The returned candidates are ordered by descending score.
    ///
    /// # Parameters
    ///
    /// - `analysis`: Current game analysis containing the legal candidates.
    /// - `contexts`: Contextual values associated with evaluated candidates.
    ///
    /// # Returns
    ///
    /// A vector of scored candidates, ordered from highest to lowest score.
    pub fn evaluate(
        &self,
        analysis: &GameAnalysis,
        contexts: &[(Candidate, ContextualValues)],
    ) -> Vec<ScoredCandidate> {
        self.evaluate_detailed(analysis, contexts)
            .into_iter()
            .map(|detailed| ScoredCandidate::new(detailed.candidate, detailed.score.score))
            .collect()
    }

    /// Returns the highest-scoring legal candidate, if one exists.
    ///
    /// This method evaluates all legal candidates and retrieves the first
    /// result from the descending score order.
    ///
    /// # Parameters
    ///
    /// - `analysis`: Current game analysis containing the legal candidates.
    /// - `contexts`: Contextual values associated with evaluated candidates.
    ///
    /// # Returns
    ///
    /// The highest-scoring candidate, or `None` if no candidates are available.
    pub fn best_candidate(
        &self,
        analysis: &GameAnalysis,
        contexts: &[(Candidate, ContextualValues)],
    ) -> Option<ScoredCandidate> {
        self.evaluate(analysis, contexts).into_iter().next()
    }

    /// Evaluates a single candidate using this MAGI's personality configuration.
    ///
    /// The candidate's action determines which personality weights are applied.
    /// Its target is preserved in the returned scored candidate.
    ///
    /// # Parameters
    ///
    /// - `candidate`: Candidate action to evaluate.
    /// - `context`: Contextual values describing the current situation.
    ///
    /// # Returns
    ///
    /// A `ScoredCandidate` containing a clone of the input candidate and
    /// its calculated score.
    pub fn evaluate_candidate(&self, candidate: &Candidate, context: &ContextualValues) -> ScoredCandidate {
        let score = calculate_score(candidate.action, &self.personality, context, &self.action_map);

        ScoredCandidate::new(candidate.clone(), score)
    }

    /// Evaluates every legal candidate while preserving detailed scoring data.
    ///
    /// For each legal candidate, the method searches for matching contextual
    /// values using both the action type and target. When a matching context
    /// exists, the detailed scoring function calculates the candidate's score,
    /// total weight, and individual personality contributions.
    ///
    /// If no matching context is found, the candidate receives a default
    /// detailed score with zero values and no contributions.
    ///
    /// The results are sorted by descending score, allowing the decision
    /// monitor to display both the ranking and the individual contributions
    /// that influenced each evaluation.
    ///
    /// # Parameters
    ///
    /// - `analysis`: Current game analysis containing the legal candidates.
    /// - `contexts`: Contextual values associated with evaluated candidates.
    ///
    /// # Returns
    ///
    /// A vector of detailed scored candidates, ordered from highest to
    /// lowest score.
    pub fn evaluate_detailed(
        &self,
        analysis: &GameAnalysis,
        contexts: &[(Candidate, ContextualValues)],
    ) -> Vec<DetailedScoredCandidate> {
        let mut results: Vec<DetailedScoredCandidate> = analysis
            .legal_candidates
            .iter()
            .map(|candidate| {
                let context = contexts
                    .iter()
                    .find(|(evaluated, _)| evaluated.action == candidate.action && evaluated.target == candidate.target)
                    .map(|(_, context)| context);

                let score = match context {
                    Some(context) => {
                        calculate_detailed_score(candidate.action, &self.personality, context, &self.action_map)
                    }
                    None => crate::magi_system_2::scoring::DetailedScore {
                        score: 0.0,
                        total_weight: 0.0,
                        contributions: Vec::new(),
                    },
                };

                DetailedScoredCandidate {
                    candidate: candidate.clone(),
                    score,
                }
            })
            .collect();

        results.sort_by(|a, b| b.score.score.total_cmp(&a.score.score));

        results
    }
}
