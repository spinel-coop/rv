use std::str::FromStr;

use crate::{
    engine::RubyEngine,
    request::{ReleasedRubyRequest, RequestError, RubyRequest, VersionPart},
};
use rv_version::{Version, VersionSegment};
use serde_with::{DeserializeFromStr, SerializeDisplay};

/// A specific version of Ruby, which can be run and downloaded.
/// This is different from a RubyRequest, which represents a range of possible
/// Ruby versions.
#[derive(Debug, Clone, PartialEq, Eq, DeserializeFromStr, SerializeDisplay, Hash)]
pub struct RubyVersion {
    pub engine: RubyEngine,
    pub major: VersionPart,
    pub minor: VersionPart,
    pub patch: Option<VersionPart>,
    pub patchlevel: Option<VersionPart>,
    pub tiny: Option<VersionPart>,
    pub prerelease: Option<String>,
}

impl Ord for RubyVersion {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        use std::cmp::Ordering;

        let engine_order = self.engine.cmp(&other.engine);
        if engine_order != Ordering::Equal {
            return engine_order;
        }

        let version_order = if self.major != other.major {
            self.major.cmp(&other.major)
        } else if self.minor != other.minor {
            self.minor.cmp(&other.minor)
        } else if self.patch != other.patch {
            self.patch.cmp(&other.patch)
        } else if self.tiny != other.tiny {
            self.tiny.cmp(&other.tiny)
        } else {
            match (&self.prerelease, &other.prerelease) {
                (None, None) => Ordering::Equal,
                (None, Some(_prerelease)) => Ordering::Greater,
                (Some(_prerelease), None) => Ordering::Less,
                (prerelease, other_prerelease) => prerelease.cmp(other_prerelease),
            }
        };

        version_order.then_with(|| self.patchlevel.cmp(&other.patchlevel))
    }
}

impl PartialOrd for RubyVersion {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// Ways a Ruby version can fail to be parsed.
#[derive(thiserror::Error, Debug)]
pub enum ParseVersionError {
    #[error(transparent)]
    Invalid(#[from] RequestError),
    #[error("Missing major version")]
    MissingMajor,
    #[error("Missing minor version")]
    MissingMinor,
    #[error("Missing patch version")]
    MissingPatch,
    #[error("Cannot use the dev version of Ruby here")]
    CannotUseDev,
}

impl FromStr for RubyVersion {
    type Err = ParseVersionError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        match RubyRequest::from_str(input)? {
            RubyRequest::Dev => Err(ParseVersionError::CannotUseDev),
            RubyRequest::Released(request) => Self::from_released(request),
        }
    }
}

/// If the Ruby request is very specific, it can be made into a specific Ruby version.
impl TryFrom<RubyRequest> for RubyVersion {
    type Error = ParseVersionError;

    fn try_from(request: RubyRequest) -> Result<Self, Self::Error> {
        match request {
            RubyRequest::Dev => Err(ParseVersionError::CannotUseDev),
            RubyRequest::Released(request) => Self::try_from(request),
        }
    }
}

/// If the Ruby request is very specific, it can be made into a specific Ruby version.
impl TryFrom<ReleasedRubyRequest> for RubyVersion {
    type Error = ParseVersionError;

    fn try_from(request: ReleasedRubyRequest) -> Result<Self, Self::Error> {
        if request.patch.is_none() {
            return Err(ParseVersionError::MissingPatch);
        }

        Self::from_released(request)
    }
}

impl From<RubyVersion> for RubyRequest {
    fn from(version: RubyVersion) -> Self {
        Self::Released(ReleasedRubyRequest {
            engine: version.engine,
            major: Some(version.major),
            minor: Some(version.minor),
            patch: version.patch,
            tiny: version.tiny,
            prerelease: version.prerelease,
        })
    }
}

impl From<&RubyVersion> for Version {
    fn from(version: &RubyVersion) -> Self {
        let mut segments = vec![
            VersionSegment::Number(u64::from(version.major)),
            VersionSegment::Number(u64::from(version.minor)),
        ];

        if let Some(patch) = version.patch {
            segments.push(VersionSegment::Number(u64::from(patch)))
        };

        if let Some(tiny) = version.tiny {
            segments.push(VersionSegment::Number(u64::from(tiny)))
        };

        if let Some(ref prerelease) = version.prerelease {
            segments.push(VersionSegment::String(prerelease.to_string()))
        };

        Self {
            version: version.number(),
            segments,
        }
    }
}

impl RubyVersion {
    fn from_released(request: ReleasedRubyRequest) -> Result<Self, ParseVersionError> {
        let major = request.major.ok_or(ParseVersionError::MissingMajor)?;
        let minor = request.minor.ok_or(ParseVersionError::MissingMinor)?;

        Ok(Self {
            engine: request.engine,
            major,
            minor,
            patch: request.patch,
            patchlevel: None,
            tiny: request.tiny,
            prerelease: request.prerelease,
        })
    }

    /// Does this version satisfy the given Ruby requested range?
    pub fn satisfies(&self, request: &RubyRequest) -> bool {
        let request = match request {
            RubyRequest::Dev => return false,
            RubyRequest::Released(request) => request,
        };
        if self.engine != request.engine {
            return false;
        }
        if let Some(major) = request.major
            && self.major != major
        {
            return false;
        }
        if let Some(minor) = request.minor
            && self.minor != minor
        {
            return false;
        }
        if let Some(patch) = request.patch
            && self.patch != Some(patch)
        {
            return false;
        }
        if request.tiny.is_some() && self.tiny != request.tiny {
            return false;
        }
        if self.prerelease != request.prerelease {
            return false;
        }

        true
    }

    /// Get the Ruby number. Basically like calling `.to_string()` except without the Ruby engine.
    pub fn number(&self) -> String {
        use std::fmt::Write;
        let mut version = format!("{}.{}", self.major, self.minor);

        if let Some(patch) = self.patch {
            version.push('.');
            write!(&mut version, "{}", patch).unwrap();
        }

        if let Some(tiny) = self.tiny {
            version.push('.');
            write!(&mut version, "{}", tiny).unwrap();
        }
        if let Some(ref prerelease) = self.prerelease {
            version.push('-');
            version.push_str(prerelease);
        }
        version
    }

    /// ABI compatibility version for this ruby version.
    pub fn abi(&self) -> String {
        format!("{}.{}.0", self.major, self.minor)
    }

    /// Is this ruby version a prerelease.
    pub fn is_prerelease(&self) -> bool {
        self.prerelease.is_some()
    }
}

impl std::fmt::Display for RubyVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}-{}", self.engine, self.number())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ordering_distinguishes_engines() {
        let ruby: RubyVersion = "ruby-3.2.0".parse().unwrap();
        let jruby: RubyVersion = "jruby-3.2.0".parse().unwrap();
        let unknown = RubyVersion {
            engine: RubyEngine::Unknown("ruby".into()),
            ..ruby.clone()
        };

        assert_ne!(ruby, jruby);
        assert_ne!(ruby, unknown);
        assert!(ruby < jruby);
        assert!(jruby < unknown);
        assert!(ruby < unknown);
        let versions = std::collections::BTreeSet::from([ruby, jruby, unknown]);
        assert_eq!(versions.len(), 3);
    }

    #[test]
    fn test_ordering_groups_engines_before_versions() {
        let ruby: RubyVersion = "ruby-9.9.9".parse().unwrap();
        let jruby: RubyVersion = "jruby-1.0.0".parse().unwrap();
        assert!(ruby.engine < jruby.engine);
        assert!(ruby < jruby);
        assert!(jruby > ruby);
    }

    #[test]
    fn test_ordering_distinguishes_patchlevels() {
        let original: RubyVersion = "ruby-3.2.0".parse().unwrap();
        let patched = RubyVersion {
            patchlevel: Some(0),
            ..original.clone()
        };
        let later_patch = RubyVersion {
            patchlevel: Some(1),
            ..original.clone()
        };

        assert_ne!(original, patched);
        assert!(original < patched);
        assert!(patched < later_patch);
        let versions = std::collections::BTreeSet::from([original, patched, later_patch]);
        assert_eq!(versions.len(), 3);
    }

    #[test]
    fn test_ordering_preserves_decisive_version_components() {
        for (greater, lesser) in [
            ("ruby-3.2.0", "ruby-3.1.9"),
            ("ruby-3.2.0.1", "ruby-3.2.0.0"),
            ("ruby-3.2.0", "ruby-3.2.0-rc1"),
            ("ruby-3.2.0-rc2", "ruby-3.2.0-rc1"),
        ] {
            let greater: RubyVersion = greater.parse().unwrap();
            let mut lesser: RubyVersion = lesser.parse().unwrap();
            lesser.patchlevel = Some(u32::MAX);

            assert!(greater > lesser);
            assert!(lesser < greater);
        }
    }

    #[test]
    fn test_a_version_without_a_patch_number() {
        use crate::canonical_name::CanonicalName as _;
        use std::str::FromStr as _;

        let version = RubyVersion::from_str("ruby-0.49").unwrap();

        assert_eq!(version.engine, RubyEngine::Ruby);
        assert_eq!(version.major, 0);
        assert_eq!(version.minor, 49);
        assert_eq!(version.patch, None);
        assert_eq!(version.number(), "0.49");
        assert_eq!(version.to_string(), "ruby-0.49");
        assert_eq!(version.canonical_name(), "0.49");

        // A request for 0.49 is a range like any other two-number version, so it
        // has to go through the index to become a version. This is what keeps
        // `rv ruby install jruby-9.4` resolving to the newest 9.4.x.
        let request = match RubyRequest::from_str("ruby-0.49") {
            Ok(RubyRequest::Released(request)) => request,
            other => panic!("expected a released request, got {other:?}"),
        };
        assert_eq!(request.patch, None);
        assert_eq!(
            RubyVersion::try_from(request).unwrap_err().to_string(),
            "Missing patch version"
        );
    }

    #[test]
    fn test_parsing_supported_ruby_versions() {
        use std::str::FromStr as _;

        let versions = [
            "ruby-3.2.0",
            "ruby-3.2.0-preview1",
            "ruby-3.2.0-preview2",
            "ruby-3.2.0-preview3",
            "ruby-3.2.0-rc1",
            "ruby-3.2.1",
            "ruby-3.2.2",
            "ruby-3.2.3",
            "ruby-3.2.4",
            "ruby-3.2.5",
            "ruby-3.2.6",
            "ruby-3.2.7",
            "ruby-3.2.8",
            "ruby-3.2.9",
            "ruby-3.3.0",
            "ruby-3.3.0-preview1",
            "ruby-3.3.0-preview2",
            "ruby-3.3.0-preview3",
            "ruby-3.3.0-rc1",
            "ruby-3.3.1",
            "ruby-3.3.2",
            "ruby-3.3.3",
            "ruby-3.3.4",
            "ruby-3.3.5",
            "ruby-3.3.6",
            "ruby-3.3.7",
            "ruby-3.3.8",
            "ruby-3.3.9",
            "ruby-3.4.0",
            "ruby-3.4.0-preview1",
            "ruby-3.4.0-preview2",
            "ruby-3.4.0-rc1",
            "ruby-3.4.1",
            "ruby-3.4.2",
            "ruby-3.4.3",
            "ruby-3.4.4",
            "ruby-3.4.5",
            "ruby-3.5.0-preview1",
            "ruby-4.0.0",
            "jruby-9.4.0.0",
            "jruby-9.4.1.0",
            "jruby-9.4.10.0",
            "jruby-9.4.11.0",
            "jruby-9.4.12.0",
            "jruby-9.4.12.1",
            "jruby-9.4.13.0",
            "jruby-9.4.2.0",
            "jruby-9.4.3.0",
            "jruby-9.4.4.0",
            "jruby-9.4.5.0",
            "jruby-9.4.6.0",
            "jruby-9.4.7.0",
            "jruby-9.4.8.0",
            "jruby-9.4.9.0",
            "mruby-3.2.0",
            "mruby-3.3.0",
            "mruby-3.4.0",
            "picoruby-3.0.0",
            "truffleruby-24.1.0",
            "truffleruby-24.1.1",
            "truffleruby-24.1.2",
            "truffleruby-24.2.0",
            "truffleruby-24.2.1",
            "truffleruby+graalvm-24.1.0",
            "truffleruby+graalvm-24.1.1",
            "truffleruby+graalvm-24.1.2",
            "truffleruby+graalvm-24.2.0",
            "truffleruby+graalvm-24.2.1",
        ];

        for version_str in versions {
            // Invariant: all these strings should be valid Ruby versions.
            let version = RubyVersion::from_str(version_str)
                .unwrap_or_else(|_| panic!("Failed to parse version in {version_str}"));
            let output = version.to_string();
            assert_eq!(
                output, version_str,
                "Parsed output does not match input for {version_str}"
            );
            // Invariant: all Ruby versions should be convertible into RubyRequest
            // and back to RubyVersion, unchanged.
            let request = RubyRequest::from(version.clone());
            let version_out = RubyVersion::try_from(request).unwrap();
            assert_eq!(
                version_out, version,
                "Version did not survive the roundtrip to/from RubyRequest"
            );
            // Invariant: the number should appear in the version.
            let num = version.number();
            assert!(version_str.contains(&num));
        }
    }
}
