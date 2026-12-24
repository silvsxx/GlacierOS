//! CPU feature policy for the Glacier Kernel boot baseline.
//!
//! The policy is pure and host-testable: the kernel collects raw CPUID leaves
//! and passes them here, while tests can exercise accepted and rejected CPU
//! feature combinations without executing CPUID. The only mandatory feature
//! for Fusion 1.0.0 is x86_64 long mode; optional features are reported but
//! not required because the kernel explicitly uses only baseline mechanisms
//! (PIT, legacy PIC, no SSE/FPU state in kernel code).

use core::fmt;

/// CPUID feature bits this kernel knows about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feature {
    Fpu,
    Tsc,
    Pae,
    Apic,
    Sse,
    Sse2,
    Pge,
    Nx,
    Rdtscp,
    LongMode,
}

impl Feature {
    /// Stable short label used in boot logs.
    pub fn name(self) -> &'static str {
        match self {
            Self::Fpu => "fpu",
            Self::Tsc => "tsc",
            Self::Pae => "pae",
            Self::Apic => "apic",
            Self::Sse => "sse",
            Self::Sse2 => "sse2",
            Self::Pge => "pge",
            Self::Nx => "nx",
            Self::Rdtscp => "rdtscp",
            Self::LongMode => "long-mode",
        }
    }
}

/// Features that the Fusion 1.0.0 kernel cannot boot without.
pub const REQUIRED_FEATURES: &[Feature] = &[Feature::LongMode];

/// Optional features reported at boot when present.
pub const OPTIONAL_FEATURES: &[Feature] = &[
    Feature::Fpu,
    Feature::Tsc,
    Feature::Pae,
    Feature::Apic,
    Feature::Sse,
    Feature::Sse2,
    Feature::Pge,
    Feature::Nx,
    Feature::Rdtscp,
];

/// Raw CPUID leaf data relevant to the boot policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CpuCapabilities {
    /// Highest basic CPUID leaf supported (EAX of leaf 0).
    pub max_basic_leaf: u32,
    /// Highest extended CPUID leaf supported (EAX of leaf 0x8000_0000).
    pub max_extended_leaf: u32,
    /// Basic feature bits (ECX of leaf 1). Zero if leaf 1 is unavailable.
    pub feature_ecx: u32,
    /// Basic feature bits (EDX of leaf 1). Zero if leaf 1 is unavailable.
    pub feature_edx: u32,
    /// Extended feature bits (ECX of leaf 0x8000_0001).
    pub ext_feature_ecx: u32,
    /// Extended feature bits (EDX of leaf 0x8000_0001).
    pub ext_feature_edx: u32,
}

impl CpuCapabilities {
    /// True when the extended processor-info leaf group is advertised.
    pub fn has_extended_info(&self) -> bool {
        self.max_extended_leaf >= 0x8000_0001
    }

    /// Query a single feature bit. Returns false when the originating leaf is
    /// not advertised by the CPU.
    pub fn has(&self, feature: Feature) -> bool {
        let leaf1 = self.max_basic_leaf >= 1;
        let ext = self.has_extended_info();
        match feature {
            Feature::Fpu => leaf1 && bit(self.feature_edx, 0),
            Feature::Tsc => leaf1 && bit(self.feature_edx, 4),
            Feature::Pae => leaf1 && bit(self.feature_edx, 6),
            Feature::Apic => leaf1 && bit(self.feature_edx, 9),
            Feature::Sse => leaf1 && bit(self.feature_edx, 25),
            Feature::Sse2 => leaf1 && bit(self.feature_edx, 26),
            Feature::Pge => leaf1 && bit(self.feature_edx, 23),
            Feature::Nx => ext && bit(self.ext_feature_edx, 20),
            Feature::Rdtscp => ext && bit(self.ext_feature_edx, 27),
            Feature::LongMode => ext && bit(self.ext_feature_edx, 29),
        }
    }

    /// List of required features absent on this CPU, in [`REQUIRED_FEATURES`]
    /// order.
    pub fn missing_required(&self) -> MissingFeatures {
        let mut missing = MissingFeatures { bits: 0 };
        for (index, feature) in REQUIRED_FEATURES.iter().enumerate() {
            if !self.has(*feature) {
                missing.bits |= 1u32 << index;
            }
        }
        missing
    }

    /// Format the vendor string from CPUID leaf 0 registers.
    pub fn vendor_string(ebx: u32, edx: u32, ecx: u32) -> [u8; 12] {
        let mut out = [0u8; 12];
        out[0..4].copy_from_slice(&ebx.to_le_bytes());
        out[4..8].copy_from_slice(&edx.to_le_bytes());
        out[8..12].copy_from_slice(&ecx.to_le_bytes());
        out
    }

    /// Format the 48-byte processor brand string from leaves 0x8000_0002 to
    /// 0x8000_0004.
    pub fn brand_string(leaves: [u32; 12]) -> [u8; 48] {
        let mut out = [0u8; 48];
        for (index, leaf) in leaves.iter().enumerate() {
            let start = index * 4;
            out[start..start + 4].copy_from_slice(&leaf.to_le_bytes());
        }
        out
    }
}

fn bit(value: u32, index: u32) -> bool {
    (value >> index) & 1 != 0
}

/// Bit set of missing required features.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MissingFeatures {
    bits: u32,
}

impl MissingFeatures {
    /// True when every required feature is present.
    pub fn is_empty(&self) -> bool {
        self.bits == 0
    }

    /// Number of missing required features.
    pub fn len(&self) -> usize {
        self.bits.count_ones() as usize
    }

    /// Iterate over missing required features.
    pub fn iter(&self) -> MissingFeatureIter {
        MissingFeatureIter {
            remaining: self.bits,
            index: 0,
        }
    }
}

impl fmt::Display for MissingFeatures {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut first = true;
        for feature in self.iter() {
            if !first {
                f.write_str(", ")?;
            }
            first = false;
            f.write_str(feature.name())?;
        }
        Ok(())
    }
}

/// Iterator over missing required features.
#[derive(Debug, Clone)]
pub struct MissingFeatureIter {
    remaining: u32,
    index: usize,
}

impl Iterator for MissingFeatureIter {
    type Item = Feature;

    fn next(&mut self) -> Option<Self::Item> {
        while self.index < REQUIRED_FEATURES.len() {
            let index = self.index;
            self.index += 1;
            if self.remaining & (1u32 << index) != 0 {
                self.remaining &= !(1u32 << index);
                return REQUIRED_FEATURES.get(index).copied();
            }
        }
        None
    }
}

/// CPU policy evaluation errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuPolicyError {
    /// CPU does not advertise the extended CPUID leaf group required for
    /// long-mode detection.
    NoExtendedCpuid,
    /// One or more required features are missing.
    MissingRequired(MissingFeatures),
}

impl fmt::Display for CpuPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoExtendedCpuid => f.write_str("extended CPUID leaf 0x80000001 is unavailable"),
            Self::MissingRequired(missing) => write!(f, "required CPU features missing: {missing}"),
        }
    }
}

/// Result of evaluating the CPU boot policy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CpuPolicyReport {
    pub capabilities: CpuCapabilities,
    pub present_optional: u32,
    pub optional_count: usize,
}

impl CpuPolicyReport {
    /// True when `feature` was observed present during evaluation.
    pub fn has_optional(&self, feature: Feature) -> bool {
        for (index, candidate) in OPTIONAL_FEATURES.iter().enumerate() {
            if *candidate == feature {
                return (self.present_optional >> index) & 1 != 0;
            }
        }
        false
    }
}

/// Evaluate the Fusion 1.0.0 CPU policy.
pub fn evaluate(capabilities: CpuCapabilities) -> Result<CpuPolicyReport, CpuPolicyError> {
    if !capabilities.has_extended_info() {
        return Err(CpuPolicyError::NoExtendedCpuid);
    }
    let missing = capabilities.missing_required();
    if !missing.is_empty() {
        return Err(CpuPolicyError::MissingRequired(missing));
    }
    let mut present_optional = 0u32;
    for (index, feature) in OPTIONAL_FEATURES.iter().enumerate() {
        if capabilities.has(*feature) {
            present_optional |= 1u32 << index;
        }
    }
    Ok(CpuPolicyReport {
        capabilities,
        present_optional,
        optional_count: OPTIONAL_FEATURES.len(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::string::ToString;

    fn host_like() -> CpuCapabilities {
        CpuCapabilities {
            max_basic_leaf: 0x16,
            max_extended_leaf: 0x8000_0008,
            feature_ecx: 0x7FFA_FBFF,
            feature_edx: 0xBFEB_FBFF,
            ext_feature_ecx: 0x121,
            ext_feature_edx: 0x2C10_0800,
        }
    }

    #[test]
    fn host_like_cpu_is_accepted() {
        let caps = host_like();
        let report = evaluate(caps).expect("host-like CPU must pass");
        assert_eq!(report.capabilities, caps);
        assert!(!report.has_optional(Feature::LongMode));
        assert!(report.has_optional(Feature::Nx));
        assert!(report.has_optional(Feature::Pae));
        assert_eq!(report.optional_count, OPTIONAL_FEATURES.len());
    }

    #[test]
    fn long_mode_is_required() {
        let mut caps = host_like();
        caps.ext_feature_edx &= !(1 << 29);
        assert!(!caps.has(Feature::LongMode));
        let err = evaluate(caps).expect_err("missing long mode must fail");
        match err {
            CpuPolicyError::MissingRequired(missing) => {
                let names: std::vec::Vec<&str> = missing.iter().map(Feature::name).collect();
                assert_eq!(names, std::vec!["long-mode"]);
                assert_eq!(missing.len(), 1);
                assert_eq!(missing.to_string(), "long-mode");
            }
            CpuPolicyError::NoExtendedCpuid => panic!("unexpected error"),
        }
    }

    #[test]
    fn missing_extended_leaf_is_rejected_before_feature_checks() {
        let mut caps = host_like();
        caps.max_extended_leaf = 0x8000_0000;
        caps.ext_feature_edx = 0;
        assert_eq!(evaluate(caps), Err(CpuPolicyError::NoExtendedCpuid));
    }

    #[test]
    fn leaf_one_feature_bits_require_leaf_one() {
        let mut caps = host_like();
        caps.max_basic_leaf = 0;
        assert!(!caps.has(Feature::Fpu));
        assert!(!caps.has(Feature::Tsc));
        assert!(!caps.has(Feature::Apic));
        // Long mode comes from the extended leaf and remains present.
        assert!(caps.has(Feature::LongMode));
        assert!(evaluate(caps).is_ok());
    }

    #[test]
    fn bit_positions_are_correct() {
        let caps = CpuCapabilities {
            max_basic_leaf: 1,
            max_extended_leaf: 0x8000_0001,
            feature_edx: (1 << 0)
                | (1 << 4)
                | (1 << 6)
                | (1 << 9)
                | (1 << 23)
                | (1 << 25)
                | (1 << 26),
            ext_feature_edx: (1 << 20) | (1 << 27) | (1 << 29),
            ..Default::default()
        };
        for feature in REQUIRED_FEATURES {
            assert!(caps.has(*feature));
        }
        for feature in OPTIONAL_FEATURES {
            assert!(caps.has(*feature), "missing {}", feature.name());
        }
        let report = evaluate(caps).expect("all features");
        for feature in OPTIONAL_FEATURES {
            assert!(report.has_optional(*feature), "missing {}", feature.name());
        }
    }

    #[test]
    fn vendor_and_brand_formatting() {
        let vendor = CpuCapabilities::vendor_string(0x756E_6547, 0x4965_6E69, 0x6C65_746E);
        assert_eq!(&vendor, b"GenuineIntel");
        let leaves = [
            u32::from_le_bytes(*b"Test"),
            u32::from_le_bytes(*b"CPU "),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
            u32::from_le_bytes(*b"0000"),
        ];
        let brand = CpuCapabilities::brand_string(leaves);
        assert_eq!(&brand[..15], b"TestCPU 0000000");
    }
}
