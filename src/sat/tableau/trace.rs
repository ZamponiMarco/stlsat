use std::collections::HashSet;

use crate::{
    formula::Formula,
    sat::{
        tableau::node::Node,
        trace::{State, Trace},
    },
};

#[cfg(test)]
mod tests;

fn extract_state(node: &Node) -> State {
    let mut seen = HashSet::new();
    let formulas = node
        .operands
        .iter()
        .map(|operand| &operand.kind)
        .filter(|formula| match formula {
            Formula::Prop(expr) => seen.insert((false, &expr.kind)),
            Formula::Not(inner) => match inner.as_ref() {
                Formula::Prop(expr) => seen.insert((true, &expr.kind)),
                _ => true,
            },
            _ => false,
        })
        .cloned()
        .collect();
    State {
        time: node.current_time,
        formulas,
    }
}

pub(super) fn extract_trace(terminal: &Node, ancestors: &[super::Frame]) -> Option<Trace> {
    // An auxiliary branch can succeed before the main branch is solved.
    if terminal.implies.is_some() || ancestors.iter().any(|frame| frame.node.implies.is_some()) {
        return None;
    }

    let states = ancestors
        .iter()
        .map(|frame| &frame.node)
        .filter(|node| node.is_poised())
        .chain(std::iter::once(terminal))
        .map(extract_state)
        .collect();
    Some(Trace::new(states))
}
