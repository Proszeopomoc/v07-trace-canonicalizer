from v07trace.container import analyze


def test_singletons_are_reported_not_invented() -> None:
    raw = b"trace_id,span_id,parent_span_id,name\nT1,A,,one\nT2,B,,two\n"
    report, results, *_ = analyze(raw, "parent", ["name"], None)
    assert report["singleton_trace_count"] == 2
    assert report["adjacent_swap_count"] == 0
    assert all(result.arrangement == (1,) for result in results)
