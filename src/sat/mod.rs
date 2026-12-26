pub mod config;
pub mod fol;
pub mod smt;
pub mod tableau;
pub mod trace;

#[cfg(test)]
pub(crate) mod tests;

/// Satisfiability verdict shared by all solver engines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SatResult<T = Option<trace::Trace>> {
    Sat(T),
    Unsat,
    /// The engine could not decide satisfiability, for example due to a depth limit.
    Unknown,
}

impl From<z3::SatResult> for SatResult {
    fn from(result: z3::SatResult) -> Self {
        match result {
            z3::SatResult::Sat => Self::Sat(None),
            z3::SatResult::Unsat => Self::Unsat,
            z3::SatResult::Unknown => Self::Unknown,
        }
    }
}

impl<T> std::fmt::Display for SatResult<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Sat(_) => "sat",
            Self::Unsat => "unsat",
            Self::Unknown => "unknown",
        })
    }
}
