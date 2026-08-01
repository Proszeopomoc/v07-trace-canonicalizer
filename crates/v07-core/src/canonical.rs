use crate::dependency::{DependencyGraph, PairCounts};
use crate::model::Trace;
use crate::parse::find_column;
use sha2::{Digest, Sha256};
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};
use std::error::Error;
use std::fmt;
use std::fmt::Write as _;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CanonicalizationError {
    InvalidStructuralColumn { index: usize, column_count: usize },
    SourceOrderViolation,
    DependencyCycle,
    DependentSwap { left: usize, right: usize },
    Serialization(String),
}

impl fmt::Display for CanonicalizationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidStructuralColumn {
                index,
                column_count,
            } => write!(
                formatter,
                "structural column index {index} is outside header width {column_count}"
            ),
            Self::SourceOrderViolation => {
                formatter.write_str("source order violates inferred dependencies")
            }
            Self::DependencyCycle => formatter.write_str("dependency graph contains a cycle"),
            Self::DependentSwap { left, right } => write!(
                formatter,
                "canonicalization would swap dependent operations {left} and {right}"
            ),
            Self::Serialization(message) => {
                write!(formatter, "canonical JSON serialization failed: {message}")
            }
        }
    }
}

impl Error for CanonicalizationError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalTrace {
    pub canonical_order: Vec<usize>,
    pub arrangement: Vec<usize>,
    pub parent_positions: Vec<isize>,
    pub structural_rows: Vec<Vec<String>>,
    pub fingerprint: String,
    pub independent_pair_count: usize,
    pub comparable_pair_count: usize,
    pub swap_count: usize,
}

fn sha256_hex(data: &[u8]) -> String {
    let digest = Sha256::digest(data);
    let mut output = String::with_capacity(64);

    for byte in digest {
        write!(&mut output, "{byte:02x}").expect("writing to a String cannot fail");
    }

    output
}

fn hash_json<T: serde::Serialize>(value: &T) -> Result<String, CanonicalizationError> {
    let encoded = serde_json::to_vec(value)
        .map_err(|error| CanonicalizationError::Serialization(error.to_string()))?;
    Ok(sha256_hex(&encoded))
}

fn adjacency_from_graph(graph: &DependencyGraph) -> Vec<BTreeSet<usize>> {
    let mut adjacency = vec![BTreeSet::new(); graph.node_count()];

    for edge in graph.edges() {
        adjacency[edge.source].insert(edge.target);
    }

    adjacency
}

fn canonical_topological_order(
    graph: &DependencyGraph,
    signatures: &[String],
    labels: &[Vec<String>],
) -> Option<Vec<usize>> {
    let adjacency = adjacency_from_graph(graph);
    let mut indegree = vec![0usize; graph.node_count()];

    for targets in &adjacency {
        for target in targets {
            indegree[*target] += 1;
        }
    }

    let mut ready = BinaryHeap::<Reverse<(String, Vec<String>, usize)>>::new();

    for (node, degree) in indegree.iter().copied().enumerate() {
        if degree == 0 {
            ready.push(Reverse((
                signatures[node].clone(),
                labels[node].clone(),
                node,
            )));
        }
    }

    let mut order = Vec::with_capacity(graph.node_count());

    while let Some(Reverse((_, _, node))) = ready.pop() {
        order.push(node);

        for target in &adjacency[node] {
            indegree[*target] -= 1;

            if indegree[*target] == 0 {
                ready.push(Reverse((
                    signatures[*target].clone(),
                    labels[*target].clone(),
                    *target,
                )));
            }
        }
    }

    (order.len() == graph.node_count()).then_some(order)
}

pub fn canonicalize_trace(
    trace: &Trace,
    header: &[String],
    graph: &DependencyGraph,
    structural_columns: &[usize],
) -> Result<CanonicalTrace, CanonicalizationError> {
    if let Some(index) = structural_columns
        .iter()
        .copied()
        .find(|index| *index >= header.len())
    {
        return Err(CanonicalizationError::InvalidStructuralColumn {
            index,
            column_count: header.len(),
        });
    }

    if graph.node_count() != trace.nodes.len() {
        return Err(CanonicalizationError::Serialization(
            "graph node count does not match trace node count".to_owned(),
        ));
    }

    if !graph.source_order_topological() {
        return Err(CanonicalizationError::SourceOrderViolation);
    }

    let labels = trace
        .nodes
        .iter()
        .map(|node| {
            structural_columns
                .iter()
                .map(|column| node.fields[*column].clone())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();

    let adjacency = adjacency_from_graph(graph);
    let mut signatures = labels
        .iter()
        .map(hash_json)
        .collect::<Result<Vec<_>, _>>()?;

    for _ in 0..trace.nodes.len().max(2) {
        let mut updated = Vec::with_capacity(trace.nodes.len());

        for (node, targets) in adjacency.iter().enumerate() {
            let mut children = targets
                .iter()
                .map(|target| signatures[*target].clone())
                .collect::<Vec<_>>();
            children.sort();

            updated.push(hash_json(&(&labels[node], &children))?);
        }

        if updated == signatures {
            break;
        }

        signatures = updated;
    }

    let canonical_order = canonical_topological_order(graph, &signatures, &labels)
        .ok_or(CanonicalizationError::DependencyCycle)?;

    let reachable = graph.reachability();
    let mut current = (0..trace.nodes.len()).collect::<Vec<_>>();
    let mut swap_count = 0usize;

    for (target_position, desired) in canonical_order.iter().copied().enumerate() {
        let relative_position = current[target_position..]
            .iter()
            .position(|node| *node == desired)
            .expect("canonical node must exist in the current arrangement");
        let mut current_position = target_position + relative_position;

        while current_position > target_position {
            let left = current[current_position - 1];
            let right = current[current_position];

            if reachable[left].contains(&right) || reachable[right].contains(&left) {
                return Err(CanonicalizationError::DependentSwap { left, right });
            }

            current.swap(current_position - 1, current_position);
            current_position -= 1;
            swap_count += 1;
        }
    }

    let mut canonical_position = vec![0usize; trace.nodes.len()];

    for (position, node) in canonical_order.iter().copied().enumerate() {
        canonical_position[node] = position;
    }

    let arrangement = canonical_position
        .iter()
        .map(|position| position + 1)
        .collect::<Vec<_>>();

    let span_column = find_column(header, &["span_id", "spanid"], true)
        .map_err(|error| CanonicalizationError::Serialization(error.to_string()))?
        .expect("required span column lookup must return an index");
    let parent_column = find_column(header, &["parent_span_id", "parentspanid"], false)
        .map_err(|error| CanonicalizationError::Serialization(error.to_string()))?;

    let mut by_span = HashMap::<String, usize>::new();

    for (index, node) in trace.nodes.iter().enumerate() {
        by_span.insert(node.fields[span_column].trim().to_owned(), index);
    }

    let mut parent_positions = Vec::with_capacity(trace.nodes.len());

    for node in &canonical_order {
        let mut parent_position = -1isize;

        if let Some(parent_column) = parent_column {
            let parent_id = trace.nodes[*node].fields[parent_column].trim();

            if let Some(parent) = by_span.get(parent_id).copied() {
                parent_position = canonical_position[parent] as isize;
            }
        }

        parent_positions.push(parent_position);
    }

    let structural_rows = canonical_order
        .iter()
        .map(|node| labels[*node].clone())
        .collect::<Vec<_>>();
    let fingerprint = hash_json(&(&structural_rows, &parent_positions))?;
    let PairCounts {
        independent,
        comparable,
    } = graph.pair_counts();

    Ok(CanonicalTrace {
        canonical_order,
        arrangement,
        parent_positions,
        structural_rows,
        fingerprint,
        independent_pair_count: independent,
        comparable_pair_count: comparable,
        swap_count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{build_dependency_graph, group_traces, load_csv, IndependenceMode};

    #[test]
    fn rejects_non_topological_source_order() {
        let raw = b"trace_id,span_id,parent_span_id,name\nT1,C,P,child\nT1,P,,parent\n";
        let loaded = load_csv(raw).expect("fixture must parse");
        let (traces, _) = group_traces(&loaded.header, loaded.nodes).expect("traces must group");
        let graph = build_dependency_graph(&traces[0], &loaded.header, IndependenceMode::Parent)
            .expect("graph must build");

        assert_eq!(
            canonicalize_trace(&traces[0], &loaded.header, &graph, &[3]),
            Err(CanonicalizationError::SourceOrderViolation)
        );
    }
}
