//! Learning budget — token and call rate limiting.
//!
//! All modes share daily budgets; deep has additional sublimits.
//! Budget is reserved before dispatch and reconciled after completion.

use super::error::LearningError;
use std::sync::{Arc, Mutex};
use ox1337claw_config::extension_settings::LearningConfig;

/// Budget usage snapshot.
#[derive(Debug, Clone, Default)]
pub struct BudgetUsage {
    pub calls_hour: u32,
    pub calls_day: u32,
    pub input_tokens_day: u64,
    pub output_tokens_day: u64,
}

/// Learning budget tracker — enforces rate limits across all modes.
///
/// Shares the canonical `LearningConfig` via `Arc` so all learning
/// components resolve policy from the same source.
pub struct LearningBudget {
    config: Arc<LearningConfig>,
    usage: Arc<Mutex<BudgetUsage>>,
}

impl LearningBudget {
    /// Create a new budget tracker.
    pub fn new(config: Arc<LearningConfig>) -> Self {
        Self {
            config,
            usage: Arc::new(Mutex::new(BudgetUsage::default())),
        }
    }

    /// Check if a model call is allowed under current budgets (read-only preview).
    ///
    /// This does not reserve budget. Use `reserve` for atomic check-and-increment.
    /// Callers must not rely on this check alone for enforcement — another
    /// thread may reserve between this check and a subsequent `reserve` call.
    pub fn check_call_allowed(
        &self,
        estimated_input_tokens: u64,
        estimated_output_tokens: u64,
    ) -> Result<(), LearningError> {
        let usage = self.usage.lock().unwrap_or_else(|e| e.into_inner());

        if usage.calls_hour >= self.config.max_model_calls_per_hour {
            return Err(LearningError::BudgetExhausted(format!(
                "hourly call limit reached: {}/{}",
                usage.calls_hour, self.config.max_model_calls_per_hour
            )));
        }

        if usage.calls_day >= self.config.max_model_calls_per_day {
            return Err(LearningError::BudgetExhausted(format!(
                "daily call limit reached: {}/{}",
                usage.calls_day, self.config.max_model_calls_per_day
            )));
        }

        if usage.input_tokens_day + estimated_input_tokens > self.config.max_input_tokens_per_day {
            return Err(LearningError::BudgetExhausted(format!(
                "daily input token limit would be exceeded: {}+{} > {}",
                usage.input_tokens_day,
                estimated_input_tokens,
                self.config.max_input_tokens_per_day
            )));
        }

        if usage.output_tokens_day + estimated_output_tokens > self.config.max_output_tokens_per_day
        {
            return Err(LearningError::BudgetExhausted(format!(
                "daily output token limit would be exceeded: {}+{} > {}",
                usage.output_tokens_day,
                estimated_output_tokens,
                self.config.max_output_tokens_per_day
            )));
        }

        Ok(())
    }

    /// Reserve budget before a model call (atomic check-and-increment).
    ///
    /// The budget check and the usage increment happen under a single lock
    /// acquisition, so concurrent callers cannot both pass the check and
    /// collectively exceed the budget.
    pub fn reserve(&self, input_tokens: u64, output_tokens: u64) -> Result<(), LearningError> {
        let mut usage = self.usage.lock().unwrap_or_else(|e| e.into_inner());

        if usage.calls_hour >= self.config.max_model_calls_per_hour {
            return Err(LearningError::BudgetExhausted(format!(
                "hourly call limit reached: {}/{}",
                usage.calls_hour, self.config.max_model_calls_per_hour
            )));
        }

        if usage.calls_day >= self.config.max_model_calls_per_day {
            return Err(LearningError::BudgetExhausted(format!(
                "daily call limit reached: {}/{}",
                usage.calls_day, self.config.max_model_calls_per_day
            )));
        }

        if usage.input_tokens_day + input_tokens > self.config.max_input_tokens_per_day {
            return Err(LearningError::BudgetExhausted(format!(
                "daily input token limit would be exceeded: {}+{} > {}",
                usage.input_tokens_day,
                input_tokens,
                self.config.max_input_tokens_per_day
            )));
        }

        if usage.output_tokens_day + output_tokens > self.config.max_output_tokens_per_day {
            return Err(LearningError::BudgetExhausted(format!(
                "daily output token limit would be exceeded: {}+{} > {}",
                usage.output_tokens_day,
                output_tokens,
                self.config.max_output_tokens_per_day
            )));
        }

        usage.calls_hour += 1;
        usage.calls_day += 1;
        usage.input_tokens_day += input_tokens;
        usage.output_tokens_day += output_tokens;
        Ok(())
    }

    /// Record actual usage after a call (reconciles reserved vs actual).
    pub fn record_actual(
        &self,
        reserved_input: u64,
        reserved_output: u64,
        actual_input: u64,
        actual_output: u64,
    ) {
        let mut usage = self.usage.lock().unwrap_or_else(|e| e.into_inner());
        // Adjust: subtract reserved, add actual
        usage.input_tokens_day = usage
            .input_tokens_day
            .saturating_sub(reserved_input)
            .saturating_add(actual_input);
        usage.output_tokens_day = usage
            .output_tokens_day
            .saturating_sub(reserved_output)
            .saturating_add(actual_output);
    }

    /// Get current usage snapshot.
    pub fn usage(&self) -> BudgetUsage {
        self.usage.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Reset daily budgets (called on period rollover).
    pub fn reset_daily(&self) {
        let mut usage = self.usage.lock().unwrap_or_else(|e| e.into_inner());
        usage.calls_day = 0;
        usage.input_tokens_day = 0;
        usage.output_tokens_day = 0;
    }

    /// Reset hourly budgets (called on period rollover).
    pub fn reset_hourly(&self) {
        let mut usage = self.usage.lock().unwrap_or_else(|e| e.into_inner());
        usage.calls_hour = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ox1337claw_config::extension_settings::LearningConfig;

    fn test_budget() -> LearningBudget {
        let config = Arc::new(LearningConfig {
            auto_start: true,
            max_model_calls_per_hour: 2,
            max_model_calls_per_day: 5,
            max_input_tokens_per_day: 1000,
            max_output_tokens_per_day: 500,
            ..Default::default()
        });
        LearningBudget::new(config)
    }

    #[test]
    fn allows_within_budget() {
        let budget = test_budget();
        assert!(budget.check_call_allowed(100, 50).is_ok());
    }

    #[test]
    fn rejects_when_hourly_limit_reached() {
        let budget = test_budget();
        budget.reserve(100, 50).unwrap();
        budget.reserve(100, 50).unwrap();
        assert!(budget.check_call_allowed(100, 50).is_err());
    }

    #[test]
    fn rejects_when_token_limit_would_be_exceeded() {
        let budget = test_budget();
        budget.reserve(900, 400).unwrap();
        assert!(budget.check_call_allowed(200, 50).is_err());
    }

    #[test]
    fn record_actual_reconciles() {
        let budget = test_budget();
        budget.reserve(200, 100).unwrap();
        budget.record_actual(200, 100, 150, 80);
        let usage = budget.usage();
        assert_eq!(usage.input_tokens_day, 150);
        assert_eq!(usage.output_tokens_day, 80);
    }

    #[test]
    fn concurrent_reserve_never_exceeds_hourly_limit() {
        use std::sync::Arc;
        use std::thread;

        let budget = Arc::new(test_budget());
        // max_model_calls_per_hour = 2 in test_budget()
        let handles: Vec<_> = (0..10)
            .map(|_| {
                let b = Arc::clone(&budget);
                thread::spawn(move || b.reserve(10, 5).is_ok())
            })
            .collect();

        let succeeded = handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .filter(|&success| success)
            .count();

        // Exactly 2 should succeed (the hourly limit), no more
        assert_eq!(succeeded, 2);
        assert_eq!(budget.usage().calls_hour, 2);
    }

    #[test]
    fn concurrent_reserve_never_exceeds_token_limit() {
        use std::sync::Arc;
        use std::thread;

        let config = Arc::new(LearningConfig {
            auto_start: true,
            max_model_calls_per_hour: 100,
            max_model_calls_per_day: 100,
            max_input_tokens_per_day: 1000,
            max_output_tokens_per_day: 500,
            ..Default::default()
        });
        let budget = Arc::new(LearningBudget::new(config));

        // Each reserve tries 600 input tokens; only 1 fits (1000 limit)
        let handles: Vec<_> = (0..10)
            .map(|_| {
                let b = Arc::clone(&budget);
                thread::spawn(move || b.reserve(600, 10).is_ok())
            })
            .collect();

        let succeeded = handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .filter(|&success| success)
            .count();

        assert_eq!(succeeded, 1);
        assert_eq!(budget.usage().input_tokens_day, 600);
    }
}
