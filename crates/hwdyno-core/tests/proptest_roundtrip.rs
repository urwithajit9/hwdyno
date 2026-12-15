//! Property test: any `HardwareProfile` survives a JSON round trip (T1.5).

use hwdyno_core::*;
use proptest::prelude::*;

// Short strings: enough to exercise escaping-free content in path-like fields.
fn text() -> impl Strategy<Value = String> {
    "[a-z/_.]{0,12}"
}

// f64 must be finite: JSON has no NaN or infinity.
fn finite() -> impl Strategy<Value = f64> {
    -1.0e12f64..1.0e12f64
}

fn source() -> impl Strategy<Value = Source> {
    prop_oneof![
        Just(Source::Sysinfo),
        Just(Source::Nvml),
        text().prop_map(|path| Source::Sysfs { path }),
        text().prop_map(|name| Source::Sysctl { name }),
        Just(Source::Dxgi),
        text().prop_map(|tool| Source::Cli { tool }),
        Just(Source::StdFeatureDetect),
        text().prop_map(|benchmark| Source::Measured { benchmark }),
        Just(Source::Override),
    ]
}

fn sourced<T: std::fmt::Debug + Clone>(
    s: impl Strategy<Value = T>,
) -> impl Strategy<Value = Sourced<T>> {
    (s, source()).prop_map(|(value, source)| Sourced { value, source })
}

fn os_family() -> impl Strategy<Value = OsFamily> {
    prop_oneof![
        Just(OsFamily::Linux),
        Just(OsFamily::Macos),
        Just(OsFamily::Windows),
        text().prop_map(OsFamily::Other),
    ]
}

fn arch() -> impl Strategy<Value = Arch> {
    prop_oneof![
        Just(Arch::X86_64),
        Just(Arch::Aarch64),
        text().prop_map(Arch::Other),
    ]
}

fn simd_feature() -> impl Strategy<Value = SimdFeature> {
    prop_oneof![
        Just(SimdFeature::Sse2),
        Just(SimdFeature::Sse3),
        Just(SimdFeature::Ssse3),
        Just(SimdFeature::Sse4_1),
        Just(SimdFeature::Sse4_2),
        Just(SimdFeature::Avx),
        Just(SimdFeature::Avx2),
        Just(SimdFeature::Fma),
        Just(SimdFeature::Avx512f),
        Just(SimdFeature::Neon),
        Just(SimdFeature::Sve),
        Just(SimdFeature::Sve2),
    ]
}

fn os_info() -> impl Strategy<Value = OsInfo> {
    (
        os_family(),
        text(),
        text(),
        proptest::option::of(text()),
        arch(),
    )
        .prop_map(|(family, name, version, kernel, arch)| OsInfo {
            family,
            name,
            version,
            kernel,
            arch,
        })
}

fn cpu_info() -> impl Strategy<Value = CpuInfo> {
    (
        (
            sourced(text()),
            sourced(text()),
            sourced(any::<u32>()),
            proptest::option::of(sourced(any::<u32>())),
        ),
        (
            proptest::option::of(sourced(any::<u64>())),
            sourced(prop::collection::vec(simd_feature(), 0..6)),
        ),
    )
        .prop_map(
            |((brand, vendor, logical_cores, physical_cores), (reported_frequency_mhz, simd))| {
                CpuInfo {
                    brand,
                    vendor,
                    logical_cores,
                    physical_cores,
                    reported_frequency_mhz,
                    simd,
                }
            },
        )
}

fn kernel() -> impl Strategy<Value = Kernel> {
    prop_oneof![Just(Kernel::Read), Just(Kernel::Copy), Just(Kernel::Triad)]
}

fn kernel_run() -> impl Strategy<Value = KernelRun> {
    (
        kernel(),
        any::<u32>(),
        any::<u32>(),
        finite(),
        finite(),
        finite(),
    )
        .prop_map(
            |(kernel, threads, passes, best_gbps, median_gbps, cv_percent)| KernelRun {
                kernel,
                threads,
                passes,
                best_gbps,
                median_gbps,
                cv_percent,
            },
        )
}

fn bandwidth_result() -> impl Strategy<Value = BandwidthResult> {
    (prop::collection::vec(kernel_run(), 0..4), any::<u64>()).prop_map(
        |(runs, working_set_bytes)| BandwidthResult {
            runs,
            working_set_bytes,
        },
    )
}

fn memory_info() -> impl Strategy<Value = MemoryInfo> {
    (
        sourced(any::<u64>()),
        sourced(any::<u64>()),
        proptest::option::of(sourced(any::<u64>())),
        proptest::option::of(bandwidth_result()),
    )
        .prop_map(
            |(total_bytes, available_bytes, swap_total_bytes, bandwidth)| MemoryInfo {
                total_bytes,
                available_bytes,
                swap_total_bytes,
                bandwidth,
            },
        )
}

fn gpu_vendor() -> impl Strategy<Value = GpuVendor> {
    prop_oneof![
        Just(GpuVendor::Nvidia),
        Just(GpuVendor::Amd),
        Just(GpuVendor::Intel),
        Just(GpuVendor::Apple),
        any::<u16>().prop_map(GpuVendor::Other),
    ]
}

fn gpu_kind() -> impl Strategy<Value = GpuKind> {
    prop_oneof![
        Just(GpuKind::Discrete),
        Just(GpuKind::Integrated),
        Just(GpuKind::Unified),
    ]
}

fn gpu_info() -> impl Strategy<Value = GpuInfo> {
    (
        (
            sourced(text()),
            gpu_vendor(),
            proptest::option::of(any::<u16>()),
            gpu_kind(),
        ),
        (
            proptest::option::of(sourced(any::<u64>())),
            proptest::option::of(sourced(any::<u64>())),
            proptest::option::of(sourced(any::<u64>())),
            proptest::option::of(sourced(text())),
        ),
    )
        .prop_map(
            |(
                (name, vendor, pci_vendor_id, kind),
                (vram_total_bytes, vram_used_bytes, usable_limit_bytes, driver_version),
            )| GpuInfo {
                name,
                vendor,
                pci_vendor_id,
                kind,
                vram_total_bytes,
                vram_used_bytes,
                usable_limit_bytes,
                driver_version,
            },
        )
}

fn note_level() -> impl Strategy<Value = NoteLevel> {
    prop_oneof![Just(NoteLevel::Info), Just(NoteLevel::Warning)]
}

fn note() -> impl Strategy<Value = Note> {
    (note_level(), text(), text()).prop_map(|(level, component, message)| Note {
        level,
        component,
        message,
    })
}

fn hardware_profile() -> impl Strategy<Value = HardwareProfile> {
    (
        (any::<u32>(), text(), text()),
        (os_info(), cpu_info(), memory_info()),
        (
            prop::collection::vec(gpu_info(), 0..4),
            prop::collection::vec(note(), 0..4),
        ),
    )
        .prop_map(
            |((schema_version, hwdyno_version, collected_at), (os, cpu, memory), (gpus, notes))| {
                HardwareProfile {
                    schema_version,
                    hwdyno_version,
                    collected_at,
                    os,
                    cpu,
                    memory,
                    gpus,
                    notes,
                }
            },
        )
}

proptest! {
    #[test]
    fn hardware_profile_json_round_trip(p in hardware_profile()) {
        let json = serde_json::to_string(&p).unwrap();
        let back: HardwareProfile = serde_json::from_str(&json).unwrap();
        prop_assert_eq!(p, back);
    }
}
