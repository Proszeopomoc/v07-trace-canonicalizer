use v07_core::restore_python_archive;

const PYTHON_ARCHIVE: &[u8] = include_bytes!("fixtures/python_v07_none_v1.v07t.bin");
const EXPECTED_RAW: &[u8] = include_bytes!("fixtures/python_v07_expected.csv.bin");

#[test]
fn restores_python_v07_archive_byte_exactly() {
    let restored = restore_python_archive(PYTHON_ARCHIVE).expect("Python V07 archive must restore");

    assert_eq!(restored.raw, EXPECTED_RAW);
    assert_eq!(restored.raw.len(), 380);
    assert_eq!(restored.trace_count, 3);
    assert_eq!(restored.metadata.codec, "none");
    assert_eq!(
        restored.metadata.original_sha256,
        "070cebf43b8f5b4f7de503a8c21a1f53edf9ca79a0241f25571b7a52ea07b06d"
    );
}
