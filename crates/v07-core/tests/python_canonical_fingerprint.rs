use serde_json::Value;
use std::collections::BTreeMap;
use v07_core::{
    build_dependency_graph_with_resources, canonicalize_trace, find_column, group_traces, load_csv,
    IndependenceMode,
};

const PYTHON_CASES: &[u8] = include_bytes!("fixtures/python_canonical_cases.csv");
const PYTHON_ORACLE: &[u8] = include_bytes!("fixtures/python_canonical_oracle.json");

#[test]
fn matches_python_canonical_order_and_fingerprint() {
    let loaded = load_csv(PYTHON_CASES).expect("Python cases must parse");
    let (traces, contiguous) =
        group_traces(&loaded.header, loaded.nodes).expect("traces must group");
    assert!(contiguous);

    let oracle: Value = serde_json::from_slice(PYTHON_ORACLE).expect("oracle must be JSON");
    let structural_columns = oracle["structural_columns"]
        .as_array()
        .expect("structural columns must be an array")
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
    let resource_columns = oracle["resource_columns"]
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
    let mode = match oracle["independence"]
        .as_str()
        .expect("independence must be a string")
    {
        "parent" => IndependenceMode::Parent,
        "temporal" => IndependenceMode::Temporal,
        "strict" => IndependenceMode::Strict,
        unexpected => panic!("unexpected independence mode: {unexpected}"),
    };

    let mut fingerprints = BTreeMap::<String, String>::new();

    for case in oracle["cases"]
        .as_array()
        .expect("oracle cases must be an array")
    {
        let trace_id = case["trace_id"]
            .as_str()
            .expect("trace_id must be a string");
        let trace = traces
            .iter()
            .find(|trace| trace.trace_id == trace_id)
            .expect("oracle trace must exist");
        let graph =
            build_dependency_graph_with_resources(trace, &loaded.header, mode, &resource_columns)
                .expect("dependency graph must build");
        let canonical = canonicalize_trace(trace, &loaded.header, &graph, &structural_columns)
            .expect("trace must canonicalize");

        let expected_arrangement = case["arrangement"]
            .as_array()
            .expect("arrangement must be an array")
            .iter()
            .map(|value| {
                value
                    .as_u64()
                    .expect("arrangement entry must be an integer") as usize
            })
            .collect::<Vec<_>>();
        let expected_parents = case["parent_canonical"]
            .as_array()
            .expect("parent positions must be an array")
            .iter()
            .map(|value| value.as_i64().expect("parent position must be an integer") as isize)
            .collect::<Vec<_>>();
        let expected_rows = case["structural_rows"]
            .as_array()
            .expect("structural rows must be an array")
            .iter()
            .map(|row| {
                row.as_array()
                    .expect("structural row must be an array")
                    .iter()
                    .map(|value| {
                        value
                            .as_str()
                            .expect("structural value must be a string")
                            .to_owned()
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();

        assert_eq!(canonical.arrangement, expected_arrangement);
        assert_eq!(canonical.parent_positions, expected_parents);
        assert_eq!(canonical.structural_rows, expected_rows);
        assert_eq!(
            canonical.fingerprint,
            case["fingerprint"]
                .as_str()
                .expect("fingerprint must be a string")
        );
        assert_eq!(
            canonical.swap_count as u64,
            case["swap_count"]
                .as_u64()
                .expect("swap count must be an integer")
        );
        assert_eq!(
            canonical.independent_pair_count as u64,
            case["independent"]
                .as_u64()
                .expect("independent count must be an integer")
        );
        assert_eq!(
            canonical.comparable_pair_count as u64,
            case["comparable"]
                .as_u64()
                .expect("comparable count must be an integer")
        );

        fingerprints.insert(trace_id.to_owned(), canonical.fingerprint);
    }

    for pair in oracle["equivalent_pairs"]
        .as_array()
        .expect("equivalent pairs must be an array")
    {
        let pair = pair.as_array().expect("pair must be an array");
        let left = pair[0].as_str().expect("left id must be a string");
        let right = pair[1].as_str().expect("right id must be a string");

        assert_eq!(
            fingerprints.get(left).expect("left fingerprint must exist"),
            fingerprints
                .get(right)
                .expect("right fingerprint must exist")
        );
    }

    for pair in oracle["distinct_pairs"]
        .as_array()
        .expect("distinct pairs must be an array")
    {
        let pair = pair.as_array().expect("pair must be an array");
        let left = pair[0].as_str().expect("left id must be a string");
        let right = pair[1].as_str().expect("right id must be a string");

        assert_ne!(
            fingerprints.get(left).expect("left fingerprint must exist"),
            fingerprints
                .get(right)
                .expect("right fingerprint must exist")
        );
    }
}
