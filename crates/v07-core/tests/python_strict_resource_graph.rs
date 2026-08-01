use serde_json::Value;
use v07_core::{
    build_dependency_graph_with_resources, find_column, group_traces, load_csv, IndependenceMode,
};

const PYTHON_CASES: &[u8] = include_bytes!("fixtures/python_strict_resource_cases.csv");
const PYTHON_ORACLE: &[u8] = include_bytes!("fixtures/python_strict_resource_oracle.json");

#[test]
fn matches_python_strict_resource_and_pair_metrics() {
    let loaded = load_csv(PYTHON_CASES).expect("Python cases must parse");
    let (traces, contiguous) =
        group_traces(&loaded.header, loaded.nodes).expect("traces must group");
    assert!(contiguous);

    let oracle: Value = serde_json::from_slice(PYTHON_ORACLE).expect("oracle must be JSON");
    let cases = oracle["cases"]
        .as_array()
        .expect("oracle cases must be an array");

    for case in cases {
        let trace_id = case["trace_id"]
            .as_str()
            .expect("trace_id must be a string");
        let mode = match case["mode"].as_str().expect("mode must be a string") {
            "parent" => IndependenceMode::Parent,
            "temporal" => IndependenceMode::Temporal,
            "strict" => IndependenceMode::Strict,
            unexpected => panic!("unexpected oracle mode: {unexpected}"),
        };

        let trace = traces
            .iter()
            .find(|trace| trace.trace_id == trace_id)
            .expect("oracle trace must exist");

        let resource_columns = case["resource_columns"]
            .as_array()
            .expect("resource columns must be an array")
            .iter()
            .map(|name| {
                find_column(
                    &loaded.header,
                    &[name.as_str().expect("column name must be a string")],
                    true,
                )
                .expect("column lookup must succeed")
                .expect("required column must have an index")
            })
            .collect::<Vec<_>>();

        let graph =
            build_dependency_graph_with_resources(trace, &loaded.header, mode, &resource_columns)
                .expect("dependency graph must build");
        let pairs = graph.pair_counts();

        assert_eq!(
            graph.parent_edge_count() as u64,
            case["parent_edge_count"]
                .as_u64()
                .expect("parent edge count must be an integer")
        );
        assert_eq!(
            graph.time_edge_count() as u64,
            case["time_edge_count"]
                .as_u64()
                .expect("time edge count must be an integer")
        );
        assert_eq!(
            graph.resource_edge_count() as u64,
            case["resource_edge_count"]
                .as_u64()
                .expect("resource edge count must be an integer")
        );
        assert_eq!(
            pairs.independent as u64,
            case["independent_pair_count"]
                .as_u64()
                .expect("independent count must be an integer")
        );
        assert_eq!(
            pairs.comparable as u64,
            case["comparable_pair_count"]
                .as_u64()
                .expect("comparable count must be an integer")
        );
        assert_eq!(
            graph.source_order_topological(),
            case["source_order_topological"]
                .as_bool()
                .expect("source-order flag must be boolean")
        );
        assert!(!graph.contains_cycle());
    }
}

#[test]
fn rejects_resource_column_outside_header() {
    let loaded = load_csv(PYTHON_CASES).expect("Python cases must parse");
    let (traces, _) = group_traces(&loaded.header, loaded.nodes).expect("traces must group");

    assert!(build_dependency_graph_with_resources(
        &traces[0],
        &loaded.header,
        IndependenceMode::Strict,
        &[loaded.header.len()],
    )
    .is_err());
}
