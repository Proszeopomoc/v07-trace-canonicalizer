use crate::error::TraceParseError;
use crate::model::Trace;
use crate::parse::find_column;
use std::cmp::Reverse;
use std::collections::{BTreeSet, BinaryHeap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IndependenceMode {
    Parent,
    Temporal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EdgeKind {
    Parent,
    Time,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DependencyEdge {
    pub source: usize,
    pub target: usize,
    pub kind: EdgeKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DependencyGraph {
    node_count: usize,
    edges: Vec<DependencyEdge>,
    adjacency: Vec<BTreeSet<usize>>,
    indegree: Vec<usize>,
    parent_edge_count: usize,
    time_edge_count: usize,
}

impl DependencyGraph {
    fn new(node_count: usize) -> Self {
        Self {
            node_count,
            edges: Vec::new(),
            adjacency: vec![BTreeSet::new(); node_count],
            indegree: vec![0; node_count],
            parent_edge_count: 0,
            time_edge_count: 0,
        }
    }

    fn add_edge(&mut self, source: usize, target: usize, kind: EdgeKind) {
        if source == target || !self.adjacency[source].insert(target) {
            return;
        }

        self.indegree[target] += 1;
        self.edges.push(DependencyEdge {
            source,
            target,
            kind,
        });

        match kind {
            EdgeKind::Parent => self.parent_edge_count += 1,
            EdgeKind::Time => self.time_edge_count += 1,
        }
    }

    #[must_use]
    pub const fn node_count(&self) -> usize {
        self.node_count
    }

    #[must_use]
    pub fn edges(&self) -> &[DependencyEdge] {
        &self.edges
    }

    #[must_use]
    pub const fn parent_edge_count(&self) -> usize {
        self.parent_edge_count
    }

    #[must_use]
    pub const fn time_edge_count(&self) -> usize {
        self.time_edge_count
    }

    #[must_use]
    pub fn source_order_topological(&self) -> bool {
        self.edges.iter().all(|edge| edge.source < edge.target)
    }

    #[must_use]
    pub fn topological_order(&self) -> Option<Vec<usize>> {
        let mut current_indegree = self.indegree.clone();
        let mut ready = BinaryHeap::<Reverse<usize>>::new();

        for (node, indegree) in current_indegree.iter().enumerate() {
            if *indegree == 0 {
                ready.push(Reverse(node));
            }
        }

        let mut order = Vec::with_capacity(self.node_count);

        while let Some(Reverse(node)) = ready.pop() {
            order.push(node);

            for target in &self.adjacency[node] {
                current_indegree[*target] -= 1;

                if current_indegree[*target] == 0 {
                    ready.push(Reverse(*target));
                }
            }
        }

        (order.len() == self.node_count).then_some(order)
    }

    #[must_use]
    pub fn contains_cycle(&self) -> bool {
        self.topological_order().is_none()
    }
}

#[must_use]
pub fn parse_int_compat(value: &str) -> Option<i128> {
    let trimmed = value.trim();

    if trimmed.is_empty() {
        return None;
    }

    if let Ok(integer) = trimmed.parse::<i128>() {
        return Some(integer);
    }

    let float = trimmed.parse::<f64>().ok()?;

    if !float.is_finite() || float < i128::MIN as f64 || float > i128::MAX as f64 {
        return None;
    }

    Some(float.trunc() as i128)
}

pub fn build_dependency_graph(
    trace: &Trace,
    header: &[String],
    mode: IndependenceMode,
) -> Result<DependencyGraph, TraceParseError> {
    let span_column = find_column(header, &["span_id", "spanid"], true)?
        .expect("required span column lookup must return an index");
    let parent_column = find_column(header, &["parent_span_id", "parentspanid"], false)?;
    let start_column = find_column(
        header,
        &["start_time_unix_nano", "starttimeunixnano", "start_time"],
        false,
    )?;
    let end_column = find_column(
        header,
        &["end_time_unix_nano", "endtimeunixnano", "end_time"],
        false,
    )?;

    let mut by_span = HashMap::<String, usize>::new();

    for (index, node) in trace.nodes.iter().enumerate() {
        by_span.insert(node.fields[span_column].trim().to_owned(), index);
    }

    let mut graph = DependencyGraph::new(trace.nodes.len());

    if let Some(parent_column) = parent_column {
        for (child, node) in trace.nodes.iter().enumerate() {
            let parent_id = node.fields[parent_column].trim();

            if let Some(parent) = by_span.get(parent_id).copied() {
                graph.add_edge(parent, child, EdgeKind::Parent);
            }
        }
    }

    if mode == IndependenceMode::Temporal {
        if let (Some(start_column), Some(end_column)) = (start_column, end_column) {
            let starts = trace
                .nodes
                .iter()
                .map(|node| parse_int_compat(&node.fields[start_column]))
                .collect::<Vec<_>>();
            let ends = trace
                .nodes
                .iter()
                .map(|node| parse_int_compat(&node.fields[end_column]))
                .collect::<Vec<_>>();

            for first in 0..trace.nodes.len() {
                for second in (first + 1)..trace.nodes.len() {
                    let (Some(first_start), Some(first_end), Some(second_start), Some(second_end)) =
                        (starts[first], ends[first], starts[second], ends[second])
                    else {
                        continue;
                    };

                    if first_end <= second_start {
                        graph.add_edge(first, second, EdgeKind::Time);
                    } else if second_end <= first_start {
                        graph.add_edge(second, first, EdgeKind::Time);
                    }
                }
            }
        }
    }

    Ok(graph)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_python_compatible_integer_forms() {
        assert_eq!(parse_int_compat("42"), Some(42));
        assert_eq!(parse_int_compat(" 1.9 "), Some(1));
        assert_eq!(parse_int_compat("-1.9"), Some(-1));
        assert_eq!(parse_int_compat(""), None);
        assert_eq!(parse_int_compat("not-a-number"), None);
    }
}
