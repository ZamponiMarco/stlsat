use std::cell::RefCell;
use std::rc::Rc;

use dot_graph::{Graph, Kind};

use crate::formula::parser::parse_formula;
use crate::sat::SatResult;
use crate::sat::config::{GeneralOptions, TableauOptions};
use crate::sat::tableau::core::UnsatCore;
use crate::sat::tableau::node::{Node, NodeFormula};
use crate::sat::tableau::solver::Solver;
use crate::sat::tableau::store::Store;
use crate::sat::tableau::trace::{Trace, TraceBuilder};

#[cfg(test)]
mod tests;

pub mod core;
pub mod graph;
pub mod node;
pub mod solver;
pub mod store;
pub mod trace;

pub struct Tableau {
    pub options: GeneralOptions,
    pub tableau_options: TableauOptions,
    pub graph: Option<Graph>,
    pub store: Option<Store>,
    pub unsat_core: Option<UnsatCore>,
    trace_builder: Option<TraceBuilder>,
    pub trace: Option<Trace>,
}

enum FrameState {
    Pending,
    Exploring {
        children: std::vec::IntoIter<Node>,
        result: SatResult,
    },
    Completed(SatResult),
}

struct Frame {
    node: Node,
    solver: Rc<RefCell<Solver>>,
    state: FrameState,
}

impl Frame {
    fn new(node: Node, solver: Rc<RefCell<Solver>>) -> Self {
        Self {
            node,
            solver,
            state: FrameState::Pending,
        }
    }

    fn propagate_child(&mut self, child: &Node, outcome: SatResult) {
        let FrameState::Exploring { children, result } = &mut self.state else {
            unreachable!("only exploring frames have children");
        };

        let auxiliary = child.implies.is_some();
        match outcome {
            // A failed auxiliary check rules out the main branch.
            SatResult::Unsat if auxiliary => {
                *children = Default::default();
                *result = SatResult::Unsat;
            }
            // Only a main branch can establish satisfiability.
            SatResult::Sat if !auxiliary => {
                *children = Default::default();
                *result = SatResult::Sat;
            }
            SatResult::Unknown if !auxiliary => *result = SatResult::Unknown,
            _ => {}
        }
    }
}

impl Tableau {
    #[must_use]
    pub fn new(options: GeneralOptions, tableau_options: TableauOptions) -> Self {
        let graph = if tableau_options.graph_output.is_some() {
            Some(Graph::new("Tableau", Kind::Graph))
        } else {
            None
        };
        let store = if tableau_options.memoization {
            Some(Store::new())
        } else {
            None
        };
        let unsat_core = if tableau_options.unsat_core_extraction {
            Some(UnsatCore::new())
        } else {
            None
        };
        let trace = if tableau_options.trace_extraction {
            Some(TraceBuilder::new())
        } else {
            None
        };
        Tableau {
            options,
            tableau_options,
            graph,
            store,
            unsat_core,
            trace_builder: trace,
            trace: None,
        }
    }

    pub fn make_tableau_from_str(&mut self, formula: &str) -> SatResult {
        // Parsing Stage
        let formula_ast = match parse_formula(formula) {
            Ok((remaining, formula_ast)) => {
                if !remaining.trim().is_empty() {
                    panic!(
                        "Unparsed input remaining after parsing formula: {}",
                        remaining
                    );
                }
                formula_ast
            }
            Err(e) => {
                panic!("Failed to parse formula, parse error: {}", e);
            }
        };

        let root = Node::from_operands(vec![NodeFormula::from(formula_ast)]);

        self.make_tableau_from_root(root)
    }

    pub fn make_tableau_from_root(&mut self, mut root: Node) -> SatResult {
        self.normalize_root(&mut root);
        self.initialize_root(&root);
        self.solve_root(root)
    }

    fn normalize_root(&self, root: &mut Node) {
        root.negative_normal_form_rewrite();

        if !self.options.mltl {
            root.mltl_rewrite();
        }

        if self.tableau_options.formula_simplifications {
            root.simplify();
        }

        root.flatten();

        if self.tableau_options.formula_optimizations {
            root.shift_bounds();
        }
    }

    fn initialize_root(&mut self, root: &Node) {
        if let Some(core) = &mut self.unsat_core {
            core.initialize_root_node(root);
        }
        self.add_graph_node(root);
    }

    fn solve_root(&mut self, root: Node) -> SatResult {
        let solver = Solver::factory(
            self.tableau_options.unsat_core_extraction,
            self.options.mltl,
            self.tableau_options.solver,
            &root,
        );
        let result = self.tableau_loop(root, solver);
        if result == SatResult::Sat
            && let Some(builder) = self.trace_builder.take()
        {
            self.trace = Some(builder.freeze());
        }
        result
    }

    fn tableau_loop(&mut self, root: Node, solver: Solver) -> SatResult {
        let mut stack = vec![Frame::new(root, Rc::new(RefCell::new(solver)))];

        loop {
            let (frame, ancestors) = stack.split_last_mut().expect("active frame");
            let advances_time = ancestors
                .last()
                .is_some_and(|parent| parent.node.current_time < frame.node.current_time);

            match &mut frame.state {
                // Check the node and decompose it if needed.
                FrameState::Pending => {
                    frame.state = match self.check_node(frame, ancestors.len(), advances_time) {
                        Some(result) => FrameState::Completed(result),
                        None => self.decompose_node(frame, advances_time),
                    };
                }
                FrameState::Exploring { children, result } => {
                    if let Some(child) = children.next() {
                        // Visit the next child.
                        let child = Frame::new(child, Rc::clone(&frame.solver));
                        stack.push(child);
                    } else {
                        // Record the result of the completed subtree.
                        match *result {
                            SatResult::Sat => self.update_trace(&frame.node),
                            SatResult::Unsat if advances_time => self.cache_rejection(&frame.node),
                            _ => {}
                        }
                        frame.state = FrameState::Completed(*result);
                    }
                }
                // Pass the result to the parent or return it at the root.
                FrameState::Completed(result) => {
                    let Some(parent) = ancestors.last_mut() else {
                        return *result;
                    };
                    parent.solver.borrow_mut().pop();
                    parent.propagate_child(&frame.node, *result);
                    stack.pop();
                }
            }
        }
    }

    fn check_node(
        &mut self,
        frame: &Frame,
        depth: usize,
        advances_time: bool,
    ) -> Option<SatResult> {
        let node = &frame.node;
        let mut solver = frame.solver.borrow_mut();
        solver.push();
        if depth > self.tableau_options.max_depth {
            return Some(SatResult::Unknown);
        }

        if !solver.check(node) {
            if depth > 0
                && let Some(core) = &mut self.unsat_core
                && let Some(new_core) = solver.extract_unsat_core()
            {
                core.add_to_unsat_core(new_core);
            }
            return Some(SatResult::Unsat);
        }

        if advances_time
            && let Some(store) = &self.store
            && store.check_rejected(&node.into())
        {
            return Some(SatResult::Unsat);
        }

        None
    }

    fn decompose_node(&mut self, frame: &mut Frame, advances_time: bool) -> FrameState {
        let node = &frame.node;
        let Some(children) = self.decompose(node) else {
            if let Some(trace) = &mut self.trace_builder {
                trace.add_node(node);
            }
            return FrameState::Completed(SatResult::Sat);
        };
        self.add_graph_children(node, &children);
        if advances_time {
            let next = frame.solver.borrow().empty_solver();
            frame.solver = Rc::new(RefCell::new(next));
        }
        FrameState::Exploring {
            children: children.into_iter(),
            result: SatResult::Unsat,
        }
    }

    fn update_trace(&mut self, node: &Node) {
        if let Some(trace) = &mut self.trace_builder {
            if node.implies.is_some() {
                trace.reset();
            } else if node.is_poised() {
                trace.add_node(node);
            }
        }
    }

    fn cache_rejection(&mut self, node: &Node) {
        if let Some(store) = &mut self.store {
            store.add_rejected(node.into());
        }
    }
}
