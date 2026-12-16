use shared::{IslandId, Round};

/// Base cooldown applied after a failed mooring attempt caused by the absence
/// of available berths.
const NO_BERTH_COOLDOWN: Round = 3;

/// Base cooldown applied after an island explicitly refuses a mooring attempt.
const ISLAND_REFUSED_COOLDOWN: Round = 8;

/// Base cooldown applied when the reason for a mooring failure is unknown.
const UNKNOWN_COOLDOWN: Round = 5;

/// Maximum cooldown allowed between repeated mooring attempts.
const MAX_COOLDOWN: Round = 24;

/// Identifies the reason why a mooring attempt failed.
///
/// The failure reason determines the base cooldown used before the ship
/// attempts to moor at the same island again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MooringFailureReason {
    /// The island had no available berth for the ship.
    NoBerth,

    /// The island explicitly refused the mooring attempt.
    IslandRefused,

    /// The mooring attempt failed for an unspecified reason.
    Unknown,
}

impl MooringFailureReason {
    /// Returns the base cooldown associated with this failure reason.
    ///
    /// The base cooldown is later adjusted according to the number of
    /// consecutive failed attempts.
    ///
    /// # Returns
    ///
    /// The initial number of rounds to wait before retrying.
    fn base_cooldown(self) -> Round {
        match self {
            Self::NoBerth => NO_BERTH_COOLDOWN,
            Self::IslandRefused => ISLAND_REFUSED_COOLDOWN,
            Self::Unknown => UNKNOWN_COOLDOWN,
        }
    }
}

/// Stores information about a failed mooring attempt at an island.
///
/// Each failure record tracks when the most recent attempt failed,
/// why it failed, and how many attempts have been made. These values
/// determine how long the island should be avoided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MooringFailure {
    /// Identifier of the island where mooring failed.
    pub island: IslandId,

    /// Round in which the most recent mooring attempt failed.
    pub failed_round: Round,

    /// Reason associated with the most recent failure.
    pub reason: MooringFailureReason,

    /// Number of recorded failed mooring attempts at this island.
    ///
    /// This value controls the exponential increase of the cooldown.
    pub attempts: u32,
}

impl MooringFailure {
    /// Calculates the cooldown for this failure record.
    ///
    /// The cooldown uses exponential backoff: each consecutive failure
    /// doubles the previous cooldown, starting from the base cooldown
    /// associated with the failure reason.
    ///
    /// The result is capped at `MAX_COOLDOWN`. Saturating arithmetic
    /// prevents integer overflow during multiplication.
    ///
    /// # Returns
    ///
    /// The number of rounds for which the island should be avoided.
    pub fn cooldown(&self) -> Round {
        let base = self.reason.base_cooldown();

        // Exponential backoff: base, 2x base, 4x base...
        let multiplier = 1u32
            .checked_shl(self.attempts.saturating_sub(1).min(31))
            .unwrap_or(u32::MAX);

        base.saturating_mul(multiplier).min(MAX_COOLDOWN)
    }

    /// Checks whether this failure record is still active.
    ///
    /// A failure remains active while the elapsed number of rounds since
    /// the recorded failure is strictly smaller than its calculated cooldown.
    ///
    /// Saturating subtraction ensures that the elapsed-round calculation
    /// cannot underflow.
    ///
    /// # Parameters
    ///
    /// - `round`: Current simulation round.
    ///
    /// # Returns
    ///
    /// `true` if the island is still within its cooldown period,
    /// or `false` if the cooldown has expired.
    pub fn is_active(&self, round: Round) -> bool {
        round.saturating_sub(self.failed_round) < self.cooldown()
    }
}

/// Maintains the history of failed mooring attempts.
///
/// The memory stores at most one failure record per island. Repeated failures
/// update the existing record and increase its attempt counter, allowing
/// the cooldown to grow over time.
#[derive(Debug, Clone, Default)]
pub struct MooringMemory {
    /// Failure records indexed logically by their island identifier.
    failures: Vec<MooringFailure>,
}

impl MooringMemory {
    /// Creates an empty mooring memory.
    ///
    /// # Returns
    ///
    /// A new `MooringMemory` with no recorded failures.
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a failed mooring attempt at the specified island.
    ///
    /// If a failure record already exists for the island, its round and
    /// reason are updated and its attempt counter is incremented.
    /// Otherwise, a new record is created with the attempt counter set to one.
    ///
    /// The attempt counter uses saturating addition to prevent overflow.
    ///
    /// # Parameters
    ///
    /// - `island`: Identifier of the island where mooring failed.
    /// - `round`: Round in which the failure occurred.
    /// - `reason`: Reason for the failed mooring attempt.
    pub fn record_failure(&mut self, island: IslandId, round: Round, reason: MooringFailureReason) {
        if let Some(failure) = self.failures.iter_mut().find(|failure| failure.island == island) {
            failure.failed_round = round;
            failure.reason = reason;
            failure.attempts = failure.attempts.saturating_add(1);
        } else {
            self.failures.push(MooringFailure {
                island,
                failed_round: round,
                reason,
                attempts: 1,
            });
        }
    }

    /// Determines whether the specified island should currently be avoided.
    ///
    /// An island should be avoided only when a failure record exists for it
    /// and that record's cooldown has not yet expired.
    ///
    /// # Parameters
    ///
    /// - `island`: Identifier of the island to check.
    /// - `round`: Current simulation round.
    ///
    /// # Returns
    ///
    /// `true` if the island has an active failure record, or `false` otherwise.
    pub fn should_avoid(&self, island: IslandId, round: Round) -> bool {
        self.failures
            .iter()
            .find(|failure| failure.island == island)
            .is_some_and(|failure| failure.is_active(round))
    }

    /// Removes the failure record associated with a successfully visited island.
    ///
    /// A successful mooring clears the island's previous failure history,
    /// including its accumulated attempt count and cooldown.
    ///
    /// # Parameters
    ///
    /// - `island`: Identifier of the island whose failure record should be removed.
    pub fn record_success(&mut self, island: IslandId) {
        self.failures.retain(|failure| failure.island != island);
    }

    /// Retrieves the failure record associated with the specified island.
    ///
    /// # Parameters
    ///
    /// - `island`: Identifier of the island to look up.
    ///
    /// # Returns
    ///
    /// A reference to the island's failure record, or `None` if no record exists.
    pub fn failure(&self, island: IslandId) -> Option<&MooringFailure> {
        self.failures.iter().find(|failure| failure.island == island)
    }

    /// Returns all recorded mooring failures.
    ///
    /// The returned slice provides read-only access to the failure history.
    ///
    /// # Returns
    ///
    /// A slice containing all stored `MooringFailure` records.
    pub fn failures(&self) -> &[MooringFailure] {
        &self.failures
    }

    /// Finds the earliest round when an unavailable island becomes available again.
    ///
    /// Only failure records whose cooldowns are currently active are considered.
    /// For each active record, the availability round is calculated by adding
    /// its cooldown to the round of the most recent failure.
    ///
    /// The earliest of these rounds is returned.
    ///
    /// # Parameters
    ///
    /// - `round`: Current simulation round, used to filter active failures.
    ///
    /// # Returns
    ///
    /// The earliest calculated availability round, or `None` if no active
    /// failure records exist.
    pub fn next_available_round(&self, round: Round) -> Option<Round> {
        self.failures
            .iter()
            .filter(|failure| failure.is_active(round))
            .map(|failure| failure.failed_round.saturating_add(failure.cooldown()))
            .min()
    }
}
