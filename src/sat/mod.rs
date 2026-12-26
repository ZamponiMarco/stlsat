pub mod config;
pub mod fol;
pub mod smt;
pub mod tableau;

#[cfg(test)]
pub(crate) mod tests;

/// Satisfiability verdict shared by all solver engines.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SatResult {
    Sat,
    Unsat,
    /// The engine could not decide satisfiability, for example due to a depth limit.
    Unknown,
}

impl From<z3::SatResult> for SatResult {
    fn from(result: z3::SatResult) -> Self {
        match result {
            z3::SatResult::Sat => Self::Sat,
            z3::SatResult::Unsat => Self::Unsat,
            z3::SatResult::Unknown => Self::Unknown,
        }
    }
}

impl std::fmt::Display for SatResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Sat => "sat",
            Self::Unsat => "unsat",
            Self::Unknown => "unknown",
        })
    }
}
