use serde_json::Value;
use v07_core::{build_dependency_graph, group_traces, load_csv, IndependenceMode};

const PYTHON_CASES: &[u8] = include_bytes!("fixtures/python_dependency_cases.csv");
const PYTHON_ORACLE: &[u8] = include_bytes!("fixtures/python_dependency_oracle.json");

#[test]
fn matches_python_parent_and_temporal_dependency_counts() {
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
            unexpected => panic!("unexpected oracle mode: {unexpected}"),
        };
        let trace = traces
            .iter()
            .find(|trace| trace.trace_id == trace_id)
            .expect("oracle trace must exist");
        let graph = build_dependency_graph(trace, &loaded.header, mode)
            .expect("dependency graph must build");

        assert_eq!(
            graph.parent_edge_count() as u64,
            case["parent_edge_count"]
                .as_u64()
                .expect("parent count must be an integer")
        );
        assert_eq!(
            graph.time_edge_count() as u64,
            case["time_edge_count"]
                .as_u64()
                .expect("time count must be an integer")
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
fn detects_parent_dependency_cycle() {
    let raw = b"trace_id,span_id,parent_span_id,name\nT1,A,B,first\nT1,B,A,second\n";
    let loaded = load_csv(raw).expect("cycle fixture must parse");
    let (traces, _) = group_traces(&loaded.header, loaded.nodes).expect("traces must group");
    let graph = build_dependency_graph(&traces[0], &loaded.header, IndependenceMode::Parent)
        .expect("dependency graph must build");

    assert_eq!(graph.parent_edge_count(), 2);
    assert!(graph.contains_cycle());
    assert_eq!(graph.topological_order(), None);
}

#[test]
fn parent_edge_wins_when_temporal_edge_is_identical() {
    let raw = b"trace_id,span_id,parent_span_id,start_time_unix_nano,end_time_unix_nano\nT1,A,,0,10\nT1,B,A,10,20\n";
    let loaded = load_csv(raw).expect("fixture must parse");
    let (traces, _) = group_traces(&loaded.header, loaded.nodes).expect("traces must group");
    let graph = build_dependency_graph(&traces[0], &loaded.header, IndependenceMode::Temporal)
        .expect("dependency graph must build");

    assert_eq!(graph.parent_edge_count(), 1);
    assert_eq!(graph.time_edge_count(), 0);
    assert_eq!(graph.topological_order(), Some(vec![0, 1]));
}
