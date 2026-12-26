use serde::{Deserialize, Serialize};

const ZERO: VersionSegment = VersionSegment::Number(0);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VersionError {
    #[error("Malformed version number string {version}")]
    MalformedVersion { version: String },
    #[error("Version cannot contain newlines: {version}")]
    ContainsNewlines { version: String },
    #[error("Version cannot start with a prerelease segment: {version}")]
    FirstSegmentIsPre { version: String },
    #[error("Versions must be entirely ASCII alphanumeric characters")]
    NoAsciiAlphanumeric,
    #[error(transparent)]
    NumberTooBig(#[from] crate::VersionSegmentError),
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum VersionSegmentError {
    #[error("Non digit found while parsing a numeric segment")]
    InvalidDigit,
    #[error(
        "{number} is too big, highest accepted numeric version is {}",
        u64::MAX
    )]
    NumberTooBig { number: String },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(test, derive(proptest_derive::Arbitrary))]
pub enum VersionSegment {
    Number(u64),
    String(String),
}

impl VersionSegment {
    pub fn new(segment: &str) -> Result<Self, VersionSegmentError> {
        match Self::parse_u64(segment) {
            Ok(num) => Ok(Self::Number(num)),
            Err(VersionSegmentError::InvalidDigit) => Ok(Self::String(segment.to_string())),
            Err(err) => Err(err),
        }
    }

    pub fn is_zero(&self) -> bool {
        matches!(self, Self::Number(0))
    }

    pub fn is_string(&self) -> bool {
        matches!(self, Self::String(_))
    }

    pub fn is_number(&self) -> bool {
        matches!(self, Self::Number(_))
    }

    pub fn increment(&mut self) {
        match self {
            Self::Number(n) => *self = Self::Number(*n + 1),
            Self::String(_) => {}
        }
    }

    /// NOTE: This is mostly copied from uv: https://github.com/astral-sh/uv/blob/f3e56e16e0302e26ea456cb51b676b35958572a0/crates/uv-pep440/src/version.rs#L2895-L2929
    ///
    /// Parses a u64 number from the given slice of ASCII digit characters.
    ///
    /// If any byte in the given slice is not [0-9], then this returns an error.
    /// Similarly, if the number parsed does not fit into a `u64`, then this
    /// returns an error.
    ///
    /// # Motivation
    ///
    /// We hand-write this for a couple reasons. Firstly, the standard library's
    /// `FromStr` impl for parsing integers requires UTF-8 validation first. We
    /// don't need that for version parsing since we stay in the realm of ASCII.
    /// Secondly, std's version is a little more flexible because it supports
    /// signed integers. So for example, it permits a leading `+` before the actual
    /// integer. We don't need that for version parsing.
    fn parse_u64(segment: &str) -> Result<u64, VersionSegmentError> {
        let mut n: u64 = 0;

        for byte in segment.bytes() {
            let digit = match byte.checked_sub(b'0') {
                None => return Err(VersionSegmentError::InvalidDigit),
                Some(digit) if digit > 9 => return Err(VersionSegmentError::InvalidDigit),
                Some(digit) => u64::from(digit),
            };

            n = n
                .checked_mul(10)
                .and_then(|n| n.checked_add(digit))
                .ok_or_else(|| VersionSegmentError::NumberTooBig {
                    number: segment.to_string(),
                })?;
        }

        Ok(n)
    }
}

impl std::fmt::Display for VersionSegment {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VersionSegment::Number(n) => write!(f, "{n}"),
            VersionSegment::String(s) => write!(f, "{s}"),
        }
    }
}

#[derive(Debug, Clone, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(proptest_derive::Arbitrary))]
pub struct Version {
    pub version: String,
    pub segments: Vec<VersionSegment>,
}

impl Version {
    pub fn new(version: impl AsRef<str>) -> Result<Self, VersionError> {
        let normalized = version.as_ref().trim();

        if normalized.is_empty() {
            return Ok(Self {
                version: "0".into(),
                segments: vec![VersionSegment::Number(0)],
            });
        }

        Ok(Self {
            version: normalized.to_string(),
            segments: Self::parse_segments(normalized)?,
        })
    }

    fn parse_segments(version: &str) -> Result<Vec<VersionSegment>, VersionError> {
        let mut segments = Vec::new();
        let mut current_segment = String::new();
        let chars = version.chars().peekable();

        for ch in chars {
            match ch {
                '.' => {
                    if current_segment.is_empty() {
                        return Err(VersionError::MalformedVersion {
                            version: version.into(),
                        });
                    }

                    segments.push(VersionSegment::new(&current_segment)?);
                    current_segment.clear();
                }
                '-' => {
                    if current_segment.is_empty() {
                        return Err(VersionError::MalformedVersion {
                            version: version.into(),
                        });
                    }

                    segments.push(VersionSegment::new(&current_segment)?);
                    current_segment.clear();

                    // Dash indicates prerelease, add "pre" marker
                    segments.push(VersionSegment::String("pre".to_string()));
                }
                '\n' => {
                    return Err(VersionError::ContainsNewlines {
                        version: version.into(),
                    });
                }
                ' ' => {
                    return Err(VersionError::MalformedVersion {
                        version: version.into(),
                    });
                }
                _ => {
                    if !ch.is_ascii_alphanumeric() {
                        return Err(VersionError::NoAsciiAlphanumeric);
                    };

                    if segments.is_empty() && ch.is_alphabetic() {
                        return Err(VersionError::FirstSegmentIsPre {
                            version: version.into(),
                        });
                    };

                    if let Some(previous_ch) = current_segment.chars().last()
                        && (previous_ch.is_alphabetic() ^ ch.is_alphabetic())
                    {
                        segments.push(VersionSegment::new(&current_segment)?);
                        current_segment.clear();
                    }

                    current_segment.push(ch);
                }
            }
        }

        if current_segment.is_empty() {
            return Err(VersionError::MalformedVersion {
                version: version.into(),
            });
        }

        segments.push(VersionSegment::new(&current_segment)?);

        if segments.is_empty() {
            segments.push(ZERO);
        }

        Ok(segments)
    }

    pub fn is_prerelease(&self) -> bool {
        self.segments.iter().any(|seg| seg.is_string())
    }

    pub fn canonical_segments(&self) -> Vec<&VersionSegment> {
        // Step 1: Split on the first string segment
        let index = self
            .segments
            .iter()
            .position(|s| s.is_string())
            .unwrap_or(self.segments.len());
        let parts: [&[VersionSegment]; 2] = self.segments.split_at(index).into();

        // Step 2: seek behind from each tail and remove contigous zero chains.
        let last_nonzero_index0 = parts[0].iter().rposition(|s| !s.is_zero()).unwrap_or(0);
        let nonzero_parts0 = parts[0].iter().take(1 + last_nonzero_index0); // `1 +` to keep at least one element.

        let last_nonzero_index1 = parts[1].iter().rposition(|s| !s.is_zero()).unwrap_or(0);
        let nonzero_parts1 = parts[1].iter().take(1 + last_nonzero_index1); // `1 +` to keep at least one element.

        // Step 3: combine the nonzero parts from each.
        let mut out = Vec::with_capacity(nonzero_parts0.len() + nonzero_parts1.len());
        out.extend(nonzero_parts0);
        out.extend(nonzero_parts1);
        out
    }

    pub fn canonical_segments_iter(&self) -> (impl Iterator<Item = &VersionSegment>, usize) {
        // Step 1: Split on the first string segment
        let index = self
            .segments
            .iter()
            .position(|s| s.is_string())
            .unwrap_or(self.segments.len());
        let parts: [&[VersionSegment]; 2] = self.segments.split_at(index).into();

        // Step 2: seek behind from each tail and remove contigous zero chains.
        let last_nonzero_index0 = parts[0].iter().rposition(|s| !s.is_zero()).unwrap_or(0);
        let nonzero_parts0 = parts[0].iter().take(1 + last_nonzero_index0); // `1 +` to keep at least one element.

        let last_nonzero_index1 = parts[1].iter().rposition(|s| !s.is_zero()).unwrap_or(0);
        let nonzero_parts1 = parts[1].iter().take(1 + last_nonzero_index1); // `1 +` to keep at least one element.

        // Step 3: combine the nonzero parts from each.
        let n = nonzero_parts0.len() + nonzero_parts1.len();
        (nonzero_parts0.chain(nonzero_parts1), n)
    }

    pub fn release(&self) -> Self {
        let segments = self
            .segments
            .clone()
            .into_iter()
            .take_while(|s| s.is_number())
            .collect::<Vec<_>>();

        Self::from(segments)
    }

    pub fn bump(&self) -> Version {
        let mut segments = self.segments.clone();

        // Remove the entire prerelease, including any numeric components.
        if let Some(index) = segments.iter().position(|s| s.is_string()) {
            segments.truncate(index);
        }

        // If there's more than one segment left, remove the last one
        if segments.len() > 1 {
            segments.pop();
        }

        // Increment the last remaining segment
        if let Some(last_segment) = segments.last_mut()
            && let VersionSegment::Number(num) = last_segment
        {
            *last_segment = VersionSegment::Number(*num + 1);
        }

        Self::from(segments)
    }

    fn from(segments: Vec<VersionSegment>) -> Self {
        if segments.is_empty() {
            Self::default()
        } else {
            let version = segments
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
                .join(".");

            Self { version, segments }
        }
    }

    /// Give the lower and upper bound for ~> on this version.
    /// The range is >= the first element of this tuple,
    /// and < the second element of this tuple.
    pub fn pessimistic_range(&self) -> (Self, Self) {
        let lower = self.to_owned();
        let upper = self.bump();
        (lower, upper)
    }
}

impl Default for Version {
    fn default() -> Self {
        Version {
            version: "0".to_string(),
            segments: vec![ZERO],
        }
    }
}

impl PartialEq for Version {
    fn eq(&self, other: &Self) -> bool {
        self.canonical_segments() == other.canonical_segments()
    }
}

impl std::hash::Hash for Version {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.canonical_segments().hash(state);
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.version)
    }
}

impl PartialOrd for Version {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Version {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;

        let (mut self_segments, len_self) = self.canonical_segments_iter();
        let (mut other_segments, len_other) = other.canonical_segments_iter();

        let max_len = len_self.max(len_other);

        for _i in 0..max_len {
            let self_seg = self_segments.next().unwrap_or(&ZERO);
            let other_seg = other_segments.next().unwrap_or(&ZERO);

            match (self_seg, other_seg) {
                (VersionSegment::Number(a), VersionSegment::Number(b)) => match a.cmp(b) {
                    Ordering::Equal => continue,
                    other => return other,
                },
                (VersionSegment::Number(_), VersionSegment::String(_)) => return Ordering::Greater,
                (VersionSegment::String(_), VersionSegment::Number(_)) => return Ordering::Less,
                (VersionSegment::String(a), VersionSegment::String(b)) => match a.cmp(b) {
                    Ordering::Equal => continue,
                    other => return other,
                },
            }
        }

        Ordering::Equal
    }
}

impl std::str::FromStr for Version {
    type Err = VersionError;

    fn from_str(s: &str) -> Result<Self, VersionError> {
        Version::new(s)
    }
}

#[cfg(test)]
mod tests {
    use std::{cmp::Ordering, str::FromStr};

    use super::*;

    #[track_caller]
    fn v(version: &str) -> Version {
        Version::new(version).unwrap()
    }

    #[test]
    fn test_version_creation() {
        assert_eq!(v("1.0").version, "1.0");
        assert_eq!(v("1.2.3").version, "1.2.3");
        assert_eq!(v("5.2.4").version, "5.2.4");
    }

    #[test]
    fn test_whitespace_handling() {
        assert_eq!(v("1.0 ").version, "1.0");
        assert_eq!(v(" 1.0 ").version, "1.0");
        assert_eq!(v("1.0\n").version, "1.0");
        assert_eq!(v("\n1.0\n").version, "1.0");
    }

    #[test]
    fn test_empty_string_defaults_to_zero() {
        assert_eq!(v("").version, "0");
        assert_eq!(v("   ").version, "0");
        assert_eq!(v(" ").version, "0");
        assert_eq!(v("\t").version, "0");
    }

    #[test]
    fn test_invalid_versions() {
        assert!(Version::new("junk").is_err());
        assert!(Version::new("1.0\n2.0").is_err());
        assert!(Version::new("1..2").is_err());
        assert!(Version::new("1.2 3.4").is_err());
        assert!(
            Version::new("2.3422222.222.222222222.22222.ads0as.dasd0.ddd2222.2.qd3e.").is_err()
        );
        assert!(Version::new(".0.0.pre").is_err());
    }

    #[test]
    fn test_version_limits() {
        let max = u64::MAX;
        assert!(Version::new(max.to_string()).is_ok());

        let too_high = u128::from(u64::MAX) + 1;
        assert!(matches!(
            Version::new(too_high.to_string()),
            Err(VersionError::NumberTooBig(
                VersionSegmentError::NumberTooBig { .. }
            ))
        ));

        // Real-world gem version with a timestamp segment > u32::MAX (fastlane)
        let fastlane_beta = v("2.15.0.beta.20170213032052");
        assert_eq!(
            fastlane_beta.segments,
            vec![
                VersionSegment::Number(2),
                VersionSegment::Number(15),
                VersionSegment::Number(0),
                VersionSegment::String("beta".to_string()),
                VersionSegment::Number(20170213032052),
            ]
        );
        assert!(fastlane_beta < v("2.15.0"));
        assert!(fastlane_beta > v("2.15.0.beta.20170213032051"));
    }

    #[test]
    fn test_version_equality() {
        assert_eq!(v("1.0"), v("1.0.0"));
        assert_eq!(v(""), v("0"));
    }

    #[test]
    fn test_version_ordering() {
        assert!(v("1.8.2") > v("0.0.0"));
        assert!(v("1.8.2") > v("1.8.2.a"));
        assert!(v("1.8.2.b") > v("1.8.2.a"));
        assert!(v("1.8.2.a10") > v("1.8.2.a9"));
    }

    #[test]
    fn test_prerelease_detection() {
        assert!(v("1.2.0.a").is_prerelease());
        assert!(v("2.9.b").is_prerelease());
        assert!(v("22.1.50.0.d").is_prerelease());
        assert!(v("1.2.d.42").is_prerelease());
        assert!(v("1.A").is_prerelease());
        assert!(v("1-1").is_prerelease());
        assert!(v("1-a").is_prerelease());

        assert!(!v("1.2.0").is_prerelease());
        assert!(!v("2.9").is_prerelease());
        assert!(!v("22.1.50.0").is_prerelease());
    }

    #[test]
    fn test_segments() {
        assert_eq!(
            v("9.8.7").segments,
            vec![
                VersionSegment::Number(9),
                VersionSegment::Number(8),
                VersionSegment::Number(7)
            ]
        );
        assert_eq!(
            v("1.0.0").segments,
            vec![VersionSegment::Number(1), ZERO, ZERO]
        );
        assert_eq!(
            v("1.0.0.a.1.0").segments,
            vec![
                VersionSegment::Number(1),
                ZERO,
                ZERO,
                VersionSegment::String("a".to_string()),
                VersionSegment::Number(1),
                ZERO,
            ]
        );
        assert_eq!(
            v("1.2.3-1").segments,
            vec![
                VersionSegment::Number(1),
                VersionSegment::Number(2),
                VersionSegment::Number(3),
                VersionSegment::String("pre".to_string()),
                VersionSegment::Number(1),
            ]
        );
    }

    #[test]
    fn test_canonical_segments() {
        assert_eq!(v("0").canonical_segments(), vec![&ZERO]);
        assert_eq!(
            v("0-rc").canonical_segments(),
            vec![
                &ZERO,
                &VersionSegment::String("pre".to_string()),
                &VersionSegment::String("rc".to_string())
            ]
        );
        assert_eq!(
            v("1.0.0").canonical_segments(),
            vec![&VersionSegment::Number(1)]
        );
        assert_eq!(
            v("1.0.1").canonical_segments(),
            vec![
                &VersionSegment::Number(1),
                &ZERO,
                &VersionSegment::Number(1)
            ]
        );
        assert_eq!(
            v("1.0.0.a.1.0").canonical_segments(),
            vec![
                &VersionSegment::Number(1),
                &VersionSegment::String("a".to_string()),
                &VersionSegment::Number(1)
            ]
        );
        assert_eq!(
            v("1.0.1-rc1").canonical_segments(),
            vec![
                &VersionSegment::Number(1),
                &ZERO,
                &VersionSegment::Number(1),
                &VersionSegment::String("pre".to_string()),
                &VersionSegment::String("rc".to_string()),
                &VersionSegment::Number(1),
            ]
        );
        assert_eq!(
            v("0.0.beta.1").canonical_segments(),
            vec![
                &ZERO,
                &VersionSegment::String("beta".to_string()),
                &VersionSegment::Number(1),
            ]
        );
        assert_eq!(
            v("1.2.3-1").canonical_segments(),
            vec![
                &VersionSegment::Number(1),
                &VersionSegment::Number(2),
                &VersionSegment::Number(3),
                &VersionSegment::String("pre".to_string()),
                &VersionSegment::Number(1)
            ]
        );
    }

    #[test]
    fn test_release_conversion() {
        assert_eq!(v("1.2.0.a").release(), v("1.2.0"));
        assert_eq!(v("1.1.rc10").release(), v("1.1"));
        assert_eq!(v("1.9.3.alpha.5").release(), v("1.9.3"));
        assert_eq!(v("1.9.3").release(), v("1.9.3"));
    }

    #[test]
    fn test_version_bump() {
        assert_eq!(v("5.2.4").bump(), v("5.3"));
        assert_eq!(v("5.2.4.a").bump(), v("5.3"));
        assert_eq!(v("5.2.4.a10").bump(), v("5.3"));
        assert_eq!(v("5.0.0").bump(), v("5.1"));
        assert_eq!(v("5").bump(), v("6"));
    }

    #[test]
    fn test_version_bump_discards_all_prerelease_components() {
        for (input, expected) in [
            ("0.a.0", "1"),
            ("1.4.a.1", "2"),
            ("1.4.a.0", "2"),
            ("1.4.2.a.1", "1.5"),
            ("1.4.a.1.b", "2"),
        ] {
            let original = v(input);
            let expected = v(expected);
            assert_eq!(original.bump(), expected);
            let (lower, upper) = original.pessimistic_range();
            assert_eq!(lower, original);
            assert_eq!(upper, expected);
        }
    }

    #[test]
    fn test_semver_style_comparisons() {
        assert!(v("1.0.0-alpha") < v("1.0.0"));
        assert!(v("1.0.0-alpha.1") < v("1.0.0-beta.2"));
        assert!(v("1.0.0-beta.2") < v("1.0.0-beta.11"));
        assert!(v("1.0.0-beta.11") < v("1.0.0-rc.1"));
        assert!(v("1.0.0-rc1") < v("1.0.0"));
    }

    #[test]
    fn test_ord() {
        assert_eq!(Ordering::Equal, v("1.0").cmp(&v("1.0.0")));
        assert_eq!(Ordering::Greater, v("1.0").cmp(&v("1.0.a")));
        assert_eq!(Ordering::Greater, v("1.8.2").cmp(&v("0.0.0")));
        assert_eq!(Ordering::Greater, v("1.8.2").cmp(&v("1.8.2.a")));
        assert_eq!(Ordering::Greater, v("1.8.2.b").cmp(&v("1.8.2.a")));
        assert_eq!(Ordering::Less, v("1.8.2.a").cmp(&v("1.8.2")));
        assert_eq!(Ordering::Greater, v("1.8.2.a10").cmp(&v("1.8.2.a9")));
        assert_eq!(Ordering::Equal, v("").cmp(&v("0")));

        assert_eq!(Ordering::Equal, v("0.beta.1").cmp(&v("0.0.beta.1")));
        assert_eq!(Ordering::Less, v("0.0.beta").cmp(&v("0.0.beta.1")));
        assert_eq!(Ordering::Less, v("0.0.beta").cmp(&v("0.beta.1")));

        assert_eq!(Ordering::Less, v("5.a").cmp(&v("5.0.0.rc2")));
        assert_eq!(Ordering::Greater, v("5.x").cmp(&v("5.0.0.rc2")));

        assert_eq!(Ordering::Equal, v("1.a1").cmp(&v("1.a01")));
    }

    #[test]
    fn test_pessimistic_range() {
        for (test_index, input, (expected_lower, expected_higher)) in [
            // From https://guides.rubygems.org/patterns/
            (2, "2.2", ("2.2.0", "3.0")),
            (3, "2.2.0", ("2.2.0", "2.3.0")),
            // From https://thoughtbot.com/blog/rubys-pessimistic-operator
            (4, "3.0.3", ("3.0.3", "3.1")),
            (5, "1.1", ("1.1", "2.0")),
            (6, "2", ("2", "3")),
        ] {
            let v: Version = input.parse().unwrap();
            let (actual_lower, actual_higher) = v.pessimistic_range();
            let expected_lower = expected_lower.parse().unwrap();
            let expected_higher = expected_higher.parse().unwrap();
            assert_eq!(
                actual_lower, expected_lower,
                "wrong lower bound for test {test_index}: input {input}, got {actual_lower}, expected {expected_lower}"
            );
            assert_eq!(
                actual_higher, expected_higher,
                "wrong upper bound for test {test_index}: input {input}, got {actual_higher}, expected {expected_higher}"
            );
        }
    }

    #[test]
    fn test_sorted() {
        let versions: Vec<_> = [
            "0.0.0.pre",
            "1.0.0.pre2",
            "1.0.0.rc",
            "1.0.0.rc2",
            "1.0.0",
            "1.1.0.a",
            "1.1.0",
        ]
        .into_iter()
        .map(|s| Version::new(s).unwrap())
        .collect();
        let mut v2 = versions.clone();
        v2.sort_unstable();
        assert_eq!(v2, versions);
    }

    #[test]
    fn must_be_ascii() {
        let err = Version::from_str("0𐌀").unwrap_err();
        assert!(matches!(err, VersionError::NoAsciiAlphanumeric));
    }
}
