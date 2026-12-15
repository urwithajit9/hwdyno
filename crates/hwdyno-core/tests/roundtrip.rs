//! Serialization round-trip tests for the core types.

use hwdyno_core::{
    Arch, BandwidthResult, HardwareProfile, Kernel, KernelRun, SCHEMA_VERSION, SimdFeature, Source,
    Sourced,
};

#[test]
fn sourced_sysfs_exact_json_and_roundtrip() {
    let s = Sourced {
        value: 42_u64,
        source: Source::Sysfs {
            path: "/sys/x".into(),
        },
    };
    let json = serde_json::to_string(&s).unwrap();
    assert_eq!(
        json,
        r#"{"value":42,"source":{"kind":"sysfs","path":"/sys/x"}}"#
    );
    assert_eq!(serde_json::from_str::<Sourced<u64>>(&json).unwrap(), s);
}

#[test]
fn unit_source_is_tagged() {
    let json = serde_json::to_string(&Source::StdFeatureDetect).unwrap();
    assert_eq!(json, r#"{"kind":"std_feature_detect"}"#);
}

#[test]
fn bandwidth_roundtrip() {
    let b = BandwidthResult {
        runs: vec![KernelRun {
            kernel: Kernel::Triad,
            threads: 8,
            passes: 5,
            best_gbps: 41.123_456_789,
            median_gbps: 40.1,
            cv_percent: 1.7,
        }],
        working_set_bytes: 1 << 28,
    };
    let json = serde_json::to_string(&b).unwrap();
    assert_eq!(serde_json::from_str::<BandwidthResult>(&json).unwrap(), b);
}

#[test]
fn example_profile_roundtrip() {
    let p: HardwareProfile =
        serde_json::from_str(include_str!("fixtures/profile_example.json")).unwrap();
    assert_eq!(p.schema_version, SCHEMA_VERSION);
    let again: HardwareProfile = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
    assert_eq!(p, again);
}

#[test]
fn enum_names() {
    assert_eq!(serde_json::to_string(&Arch::X86_64).unwrap(), r#""x86_64""#);
    assert_eq!(
        serde_json::to_string(&SimdFeature::Sse4_2).unwrap(),
        r#""sse4_2""#
    );
}
