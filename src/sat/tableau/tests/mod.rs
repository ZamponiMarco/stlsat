use crate::sat::SatResult;
use crate::sat::{
    config::{GeneralOptions, TableauOptions},
    tableau::Tableau,
    tests::solver_engine_tests,
};

fn make_test(formula_str: &str, mltl: bool) -> SatResult {
    let general = GeneralOptions {
        mltl,
        ..Default::default()
    };
    let tableau = TableauOptions {
        formula_optimizations: false,
        formula_simplifications: false,
        memoization: false,
        simple_first: false,
        ..Default::default()
    };
    let mut tableau_solver = Tableau::new(general, tableau);
    tableau_solver.make_tableau_from_str(formula_str)
}

solver_engine_tests!("tableau", make_test);

#[rstest::rstest]
#[case("a", "a")]
#[case("a || b", "a")]
fn test_terminal_sat_trace(#[case] formula: &str, #[case] expected: &str) {
    let options = TableauOptions {
        trace_extraction: true,
        ..Default::default()
    };
    let mut tableau = Tableau::new(GeneralOptions::default(), options);
    let SatResult::Sat(Some(trace)) = tableau.make_tableau_from_str(formula) else {
        panic!("SAT should produce a trace");
    };
    assert_eq!(trace.length(), 0);
    let states = trace.full_trace();
    assert_eq!(states.len(), 1);
    assert_eq!(states[0].len(), 1);
    assert_eq!(states[0][0].to_string(), expected);
}

#[test]
fn test_depth_reached() {
    let general = GeneralOptions::default();
    let options = TableauOptions {
        max_depth: 10,
        ..Default::default()
    };
    let mut tableau = Tableau::new(general, options);
    assert_eq!(
        tableau.make_tableau_from_str("(G[0,1000] F[0, 100] a) || (a && !a)"),
        SatResult::Unknown
    );
}

#[rstest::rstest]
#[case(0, "a", SatResult::Sat(None))]
#[case(0, "a && !a", SatResult::Unsat)]
#[case(0, "a || b", SatResult::Unknown)]
#[case(1, "a || b", SatResult::Sat(None))]
fn depth_limit_counts_edges_from_root(
    #[case] max_depth: usize,
    #[case] formula: &str,
    #[case] expected: SatResult,
) {
    let options = TableauOptions {
        max_depth,
        formula_optimizations: false,
        formula_simplifications: false,
        ..Default::default()
    };
    let mut tableau = Tableau::new(GeneralOptions::default(), options);
    assert_eq!(tableau.make_tableau_from_str(formula), expected);
}

#[rstest::rstest]
#[case(false)]
#[case(true)]
fn backtracking_restores_parent_constraints(#[case] memoization: bool) {
    let options = TableauOptions {
        formula_optimizations: false,
        formula_simplifications: false,
        memoization,
        trace_extraction: true,
        ..Default::default()
    };
    let mut tableau = Tableau::new(GeneralOptions::default(), options);
    let result = tableau.make_tableau_from_str("(a && F[1,1] b && G[1,1] !b) || (!a && F[1,1] c)");
    let SatResult::Sat(Some(trace)) = result else {
        panic!("Expected a trace after backtracking");
    };
    assert!(trace.eval(0).iter().any(|f| f.to_string() == "(!a)"));
    assert!(trace.eval(1).iter().any(|f| f.to_string() == "c"));
}

#[rstest::rstest]
#[case::unknown_then_unsat("F[1,1] a || false", SatResult::Unknown)]
#[case::unsat_then_unknown("false || F[1,1] a", SatResult::Unknown)]
#[case::unknown_then_sat("F[1,1] a || b", SatResult::Sat(None))]
#[case::sat_then_unknown("b || F[1,1] a", SatResult::Sat(None))]
#[case::both_unsat("false || false", SatResult::Unsat)]
#[case::both_unknown("F[1,1] a || F[1,1] b", SatResult::Unknown)]
fn disjunction_at_depth_limit(#[case] formula: &str, #[case] expected: SatResult) {
    let options = TableauOptions {
        max_depth: 1,
        formula_optimizations: false,
        formula_simplifications: false,
        ..Default::default()
    };
    let mut tableau = Tableau::new(GeneralOptions::default(), options);
    assert_eq!(tableau.make_tableau_from_str(formula), expected);
}

#[rstest::rstest]
#[case(true)]
#[case(false)]
fn auxiliary_branch_keeps_unexplored_alternatives(#[case] simple_first: bool) {
    let options = TableauOptions {
        max_depth: 2,
        simple_first,
        formula_optimizations: false,
        formula_simplifications: false,
        ..Default::default()
    };
    let mut tableau = Tableau::new(GeneralOptions::default(), options);
    // Trying F now fails immediately. Postponing it needs another level.
    assert_eq!(
        tableau.make_tableau_from_str("F[1,2] false && G[1,2] F[0,1] c"),
        SatResult::Unknown
    );
}

#[test]
fn each_result_owns_its_trace() {
    let mut tableau = Tableau::new(
        GeneralOptions::default(),
        TableauOptions {
            trace_extraction: true,
            ..Default::default()
        },
    );
    let first = tableau.make_tableau_from_str("a");
    let second = tableau.make_tableau_from_str("b");
    assert_eq!(tableau.make_tableau_from_str("a && !a"), SatResult::Unsat);
    tableau.tableau_options.trace_extraction = false;
    assert_eq!(tableau.make_tableau_from_str("c"), SatResult::Sat(None));

    for (result, expected) in [(first, "a"), (second, "b")] {
        let SatResult::Sat(Some(trace)) = result else {
            panic!("Expected a trace for {expected}");
        };
        assert_eq!(trace.eval(0)[0].to_string(), expected);
    }
}

#[test]
fn trace_records_states_in_time_order() {
    let options = TableauOptions {
        trace_extraction: true,
        ..Default::default()
    };
    let mut tableau = Tableau::new(GeneralOptions::default(), options);
    let SatResult::Sat(Some(trace)) = tableau.make_tableau_from_str("a && F[1,1] b") else {
        panic!("Expected a temporal trace");
    };
    assert_eq!(trace.length(), 1);
    assert_eq!(trace.eval(0)[0].to_string(), "a");
    assert_eq!(trace.eval(1)[0].to_string(), "b");
}

#[test]
fn simple_first_trace_includes_the_main_temporal_obligation() {
    let options = TableauOptions {
        trace_extraction: true,
        simple_first: true,
        formula_optimizations: false,
        formula_simplifications: false,
        ..Default::default()
    };
    let mut tableau = Tableau::new(GeneralOptions::default(), options);
    let SatResult::Sat(Some(trace)) = tableau.make_tableau_from_str("G[2,4] a && G[2,4] F[1,1] b")
    else {
        panic!("Expected a trace for the main branch");
    };
    for time in 2..=4 {
        assert!(trace.eval(time).iter().any(|f| f.to_string() == "a"));
        assert!(trace.eval(time + 1).iter().any(|f| f.to_string() == "b"));
    }
}
