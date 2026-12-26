use std::fmt::{self, Display};

use crate::{formula::Formula, util::join_with};

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct State {
    pub(super) time: i32,
    pub(super) formulas: Vec<Formula>,
}

/// A symbolic trace whose states hold until the next recorded timestamp.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Trace {
    states: Vec<State>,
}

impl Trace {
    /// States must be in chronological order.
    pub(super) fn new(states: Vec<State>) -> Self {
        Self { states }
    }

    /// Time of the last recorded state.
    #[must_use]
    pub fn length(&self) -> i32 {
        self.states.last().expect("empty trace").time
    }

    #[must_use]
    pub fn eval(&self, time: i32) -> Vec<Formula> {
        assert!(time >= 0);
        self.states
            .iter()
            .rev()
            .find(|state| state.time <= time)
            .map(|state| state.formulas.clone())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn full_trace(&self) -> Vec<Vec<Formula>> {
        let Some(last) = self.states.last() else {
            return Vec::new();
        };

        let mut end = last.time as usize + 1;
        let mut result = vec![Vec::new(); end];
        for state in self.states.iter().rev() {
            let start = state.time.max(0) as usize;
            if start < end {
                result[start..end].fill(state.formulas.clone());
                end = start;
            }
        }
        result
    }
}

impl Display for Trace {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for state in &self.states {
            writeln!(
                f,
                "Time {}: {}",
                state.time,
                join_with(&state.formulas, ", ")
            )?;
        }
        Ok(())
    }
}
