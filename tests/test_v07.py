from v07trace.container import analyze, make_archive, unpack_archive

RAW = (
    b"trace_id,span_id,parent_span_id,name,start_time_unix_nano,end_time_unix_nano\n"
    b"T1,A,,root,0,10\nT1,B,A,search,10,20\nT1,C,A,read,10,20\nT1,D,B,join,20,30\n"
    b"T2,A2,,root,0,10\nT2,C2,A2,read,10,20\nT2,B2,A2,search,10,20\nT2,D2,B2,join,20,30\n"
)


def test_equivalent_fingerprints() -> None:
    _, results, *_ = analyze(RAW, "temporal", ["name"], None)
    assert results[0].accepted and results[1].accepted
    assert results[0].fingerprint == results[1].fingerprint
    assert results[1].swap_count > 0 or results[0].swap_count > 0


def test_exact_pack_roundtrip() -> None:
    archive, _ = make_archive(RAW, "lzma", "temporal", ["name"], None)
    restored, _ = unpack_archive(archive)
    assert restored == RAW
