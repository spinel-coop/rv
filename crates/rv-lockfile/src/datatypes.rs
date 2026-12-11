//! Most of the types in this module borrow a string from their input,
//! so they have a lifetime 'i, which is short for 'input.

use rv_gem_types::requirement::Requirement;
use rv_gem_types::{Platform, ProjectDependency, ReleaseTuple};
use rv_ruby::version::RubyVersion;
use rv_version::Version;

#[derive(Debug, Clone, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GemfileDotLock<'i> {
    /// Dependencies sourced from a Git repo.
    pub git: Vec<GitSection<'i>>,

    /// Dependencies sourced from a RubyGems server.
    pub gem: Vec<GemSection<'i>>,

    /// Dependencies sourced from a filesystem path.
    pub path: Vec<PathSection<'i>>,

    /// Lists every triple that Bundler has resolved and included in this lockfile.
    pub platforms: Vec<Platform>,

    /// Lists every gem that this lockfile has been resolved to include
    pub dependencies: Vec<GemRange<'i>>,

    /// Which version of Ruby this lockfile was built with.
    pub ruby_version: Option<RubyVersionSection>,

    /// Which version of Bundler this lockfile was built with.
    pub bundled_with: Option<BundledWithSection>,

    /// Checksums for each dependency.
    pub checksums: Option<Vec<Checksum<'i>>>,
}

impl GemfileDotLock<'_> {
    /// Returns the total number of gem specs from RubyGems server sources.
    pub fn gem_spec_count(&self) -> usize {
        self.gem.iter().map(|s| s.specs.len()).sum()
    }

    pub fn spec_count(&self) -> usize {
        self.gem_spec_count()
            + self.git.iter().map(|s| s.specs.len()).sum::<usize>()
            + self.path.iter().map(|s| s.specs.len()).sum::<usize>()
    }
}

impl std::fmt::Display for GemfileDotLock<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        for path_section in &self.path {
            writeln!(f, "{path_section}")?;
        }

        for git_section in &self.git {
            writeln!(f, "{git_section}")?;
        }

        for gem_section in &self.gem {
            writeln!(f, "{gem_section}")?;
        }

        writeln!(f, "PLATFORMS")?;
        for platform in &self.platforms {
            writeln!(f, "  {platform}")?;
        }

        writeln!(f, "\nDEPENDENCIES")?;
        for dep in &self.dependencies {
            writeln!(f, "  {dep}")?;
        }

        if let Some(checksums) = &self.checksums {
            writeln!(f, "\nCHECKSUMS")?;

            for checksum in checksums {
                writeln!(f, "{checksum}")?;
            }
        }

        if let Some(ruby_version) = &self.ruby_version {
            writeln!(f, "\nRUBY VERSION")?;

            writeln!(f, "{ruby_version}")?;
        }

        if let Some(bundled_with) = &self.bundled_with {
            writeln!(f, "\nBUNDLED WITH")?;

            writeln!(f, "{bundled_with}")?;
        }

        Ok(())
    }
}

/// Git source that gems could come from.
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GitSection<'i> {
    /// Location of the Git repo.
    pub remote: &'i str,
    /// Commit used from the Git repo.
    pub revision: &'i str,
    /// Branch used from the Git repo.
    pub branch: Option<&'i str>,
    /// Ref used from the Git repo.
    pub git_ref: Option<&'i str>,
    /// Tag used from the Git repo.
    pub tag: Option<&'i str>,
    /// Includes git submodules, or not.
    /// Optional, defaults to false.
    pub submodules: Option<bool>,
    /// Optional gemspec glob
    pub glob: Option<&'i str>,
    /// All gems which came from this source in particular.
    pub specs: Vec<Spec>,
}

impl std::fmt::Display for GitSection<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "GIT")?;
        writeln!(f, "  remote: {}", self.remote)?;
        writeln!(f, "  revision: {}", self.revision)?;
        if let Some(git_ref) = self.git_ref {
            writeln!(f, "  ref: {git_ref}")?;
        }
        if let Some(branch) = self.branch {
            writeln!(f, "  branch: {branch}")?;
        }
        if let Some(glob) = self.glob {
            writeln!(f, "  glob: {glob}")?;
        }
        if let Some(tag) = self.tag {
            writeln!(f, "  tag: {tag}")?;
        }
        if let Some(submodules) = self.submodules {
            writeln!(f, "  submodules: {submodules}")?;
        }
        writeln!(f, "  specs:")?;
        for spec in &self.specs {
            write!(f, "{spec}")?;
        }

        Ok(())
    }
}

/// Rubygems server source that gems could come from.
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GemSection<'i> {
    /// Location of the RubyGems server.
    pub remote: Option<&'i str>,
    /// All gems which came from this source in particular.
    pub specs: Vec<Spec>,
}

impl std::fmt::Display for GemSection<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "GEM")?;
        if let Some(remote) = self.remote {
            writeln!(f, "  remote: {remote}")?;
        }
        writeln!(f, "  specs:")?;
        for spec in &self.specs {
            write!(f, "{spec}")?;
        }

        Ok(())
    }
}

/// Filesystem path that gems could come from.
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct PathSection<'i> {
    /// The filesystem path that sourced these dependencies.
    pub remote: &'i str,
    /// All gems which came from this source in particular.
    pub specs: Vec<Spec>,
}

impl std::fmt::Display for PathSection<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "PATH")?;
        writeln!(f, "  remote: {}", self.remote)?;
        writeln!(f, "  specs:")?;
        for spec in &self.specs {
            write!(f, "{spec}")?;
        }

        Ok(())
    }
}

/// A range of possible versions of a certain gem.
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct GemRange<'i> {
    pub name: &'i str,
    pub requirement: Requirement,
    /// Dependencies specified with a source other than the main Rubygems index (e.g., git dependencies, path-based, dependencies) have a ! which means they are "pinned" to that source.
    /// According to <https://stackoverflow.com/questions/7517524/understanding-the-gemfile-lock-file>.
    pub nonstandard: bool,
}

impl std::fmt::Display for GemRange<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name)?;

        if !self.requirement.is_latest_version() {
            write!(f, " ({})", self.requirement)?;
        }

        if self.nonstandard {
            write!(f, "!")?;
        }

        Ok(())
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum LockfileIndentation {
    Standard,
    ThreeSpaces,
}

impl std::fmt::Display for LockfileIndentation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Standard => write!(f, "  "),
            Self::ThreeSpaces => write!(f, "   "),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct RubyVersionSection {
    pub indentation: LockfileIndentation,
    pub cruby_version: RubyVersion,
    pub engine_version: Option<RubyVersion>,
}

impl std::fmt::Display for RubyVersionSection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}{}",
            self.indentation,
            self.cruby_version.to_gemfile_lock()
        )?;

        if let Some(engine_version) = &self.engine_version {
            write!(f, " ({})", engine_version.to_gemfile_lock())?;
        };

        Ok(())
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct BundledWithSection {
    pub indentation: LockfileIndentation,
    pub bundler_version: Version,
}

impl std::fmt::Display for BundledWithSection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}{}", self.indentation, self.bundler_version)
    }
}

/// Gem which has been locked and came from some particular source.
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Spec {
    pub release_tuple: ReleaseTuple,
    pub deps: Vec<ProjectDependency>,
}

impl std::fmt::Display for Spec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "    {}", self.release_tuple.to_gemfile_lock())?;

        if !self.deps.is_empty() {
            let dep_strs = self
                .deps
                .iter()
                .map(|d| d.to_gemfile_lock())
                .collect::<Vec<_>>()
                .join("\n      ");

            writeln!(f, "      {dep_strs}")?;
        }

        Ok(())
    }
}

/// Checksum of a particular gem version.
#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct Checksum<'i> {
    pub release_tuple: ReleaseTuple,
    pub algorithm: ChecksumAlgorithm<'i>,
    pub value: Vec<u8>,
}

impl std::fmt::Display for Checksum<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.algorithm {
            ChecksumAlgorithm::None => write!(f, "  {}", self.release_tuple.to_gemfile_lock()),
            other => write!(
                f,
                "  {} {}={}",
                self.release_tuple.to_gemfile_lock(),
                other,
                hex::encode(&self.value)
            ),
        }
    }
}

#[derive(Debug, Clone, Eq, PartialEq, Ord, PartialOrd, Hash, Default)]
pub enum ChecksumAlgorithm<'i> {
    None,
    Unknown(&'i str),
    #[default]
    SHA256,
}

impl std::fmt::Display for ChecksumAlgorithm<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => write!(f, ""),
            Self::Unknown(algo) => write!(f, "{algo}"),
            Self::SHA256 => write!(f, "sha256"),
        }
    }
}

pub(crate) trait SerializeGemfileLock {
    fn to_gemfile_lock(&self) -> String;
}

impl SerializeGemfileLock for RubyVersion {
    fn to_gemfile_lock(&self) -> String {
        use std::fmt::Write;
        let mut version = format!("{} {}.{}", self.engine, self.major, self.minor);

        if let Some(patch) = self.patch {
            version.push('.');
            write!(&mut version, "{}", patch).unwrap();
        }

        if let Some(tiny) = self.tiny {
            version.push('.');
            write!(&mut version, "{}", tiny).unwrap();
        }
        if let Some(patchlevel) = self.patchlevel {
            version.push('p');
            write!(&mut version, "{}", patchlevel).unwrap();
        }
        if let Some(ref prerelease) = self.prerelease {
            version.push('.');
            version.push_str(prerelease);
        }
        version
    }
}

impl SerializeGemfileLock for ProjectDependency {
    fn to_gemfile_lock(&self) -> String {
        if self.is_latest_version() {
            self.name.clone()
        } else {
            self.to_string()
        }
    }
}

impl SerializeGemfileLock for ReleaseTuple {
    fn to_gemfile_lock(&self) -> String {
        format!("{} ({})", self.name, self.full_version())
    }
}

#[cfg(test)]
mod tests {
    use crate::datatypes::SerializeGemfileLock;

    #[test]
    fn test_ruby_version_to_gemfile_lock() {
        use rv_ruby::version::RubyVersion;

        let ruby = RubyVersion {
            engine: "ruby".into(),
            major: 4,
            minor: 0,
            patch: Some(0),
            patchlevel: None,
            tiny: None,
            prerelease: None,
        };

        assert_eq!(ruby.to_gemfile_lock(), "ruby 4.0.0");
    }

    #[test]
    fn test_dependency_to_gemfile_lock() {
        use rv_gem_types::ProjectDependency;

        let dep = ProjectDependency::new("test".to_string(), vec![">= 1.0".to_string()]).unwrap();
        assert_eq!(dep.to_gemfile_lock(), "test (>= 1.0)");

        let dep = ProjectDependency::new("test".to_string(), vec![]).unwrap();
        assert_eq!(dep.to_gemfile_lock(), "test");
    }
}
