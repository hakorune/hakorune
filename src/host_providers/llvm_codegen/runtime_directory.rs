//! The runtime directory an artifact links, resolved once by the runner.
//!
//! The runner decides *which directory*: the one the caller named with
//! `--emit-exe-nyrt` (made absolute when received), else the directory of the
//! running `hakorune` (`current_exe()`), else none. The selected output decides
//! *which archive* it needs from that directory. Nothing here reads the
//! environment, the working directory or a project root, and nothing searches
//! a second place: a named directory without the archive is refused where it
//! points, and a missing default asks for an explicit directory.

use std::path::{Path, PathBuf};

/// The legacy runtime archive (compatibility and static-v2 executables).
pub(crate) const LEGACY_RUNTIME_ARCHIVE: &str = "libnyash_kernel.a";
/// The lifecycle runtime archive (V4 executables, physical programs and OBJ).
pub(crate) const LIFECYCLE_RUNTIME_ARCHIVE: &str = "libnyash_lifecycle_kernel.a";

/// The runner's one resolution, owned for the whole run and lent to the
/// selected output. Only [`RuntimeDirectoryV1::resolve`] (the runner) and
/// tests construct one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RuntimeDirectoryV1 {
    place: Place,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    /// `--emit-exe-nyrt DIR`, absolute.
    Named(PathBuf),
    /// The directory of the running `hakorune`.
    Adjacent(PathBuf),
    /// Neither could be determined.
    Unavailable,
}

impl RuntimeDirectoryV1 {
    /// Resolve once from the caller's `--emit-exe-nyrt` value.
    pub(crate) fn resolve(named: Option<&str>) -> Self {
        Self::resolve_with(named, std::env::current_dir().ok(), std::env::current_exe().ok())
    }

    fn resolve_with(named: Option<&str>, cwd: Option<PathBuf>, exe: Option<PathBuf>) -> Self {
        let place = if let Some(named) = named {
            let path = Path::new(named);
            Place::Named(match (path.is_absolute(), cwd) {
                (false, Some(cwd)) => cwd.join(path),
                _ => path.to_path_buf(),
            })
        } else {
            match exe.as_deref().and_then(Path::parent) {
                Some(directory) => Place::Adjacent(directory.to_path_buf()),
                None => Place::Unavailable,
            }
        };
        Self { place }
    }

    /// A test's directory, named as given; none is unavailable.
    #[cfg(test)]
    pub(crate) fn for_test(named: Option<&str>) -> Self {
        Self { place: named.map_or(Place::Unavailable, |directory| Place::Named(PathBuf::from(directory))) }
    }

    /// The directory a child process is told about only when the caller
    /// named it; a default is resolved again by the child that links.
    pub(crate) fn named(&self) -> Option<&Path> {
        match &self.place {
            Place::Named(directory) => Some(directory),
            _ => None,
        }
    }

    /// The archive `name` this output needs. A named directory returns its
    /// path as given (the consumer that opens it reports a missing file at
    /// that place); a default directory without the archive, or no
    /// directory, is refused with `required`.
    pub(crate) fn archive(&self, name: &str, required: &str) -> Result<PathBuf, String> {
        match &self.place {
            Place::Named(directory) => Ok(directory.join(name)),
            Place::Adjacent(directory) => {
                let archive = directory.join(name);
                if archive.is_file() {
                    Ok(archive)
                } else {
                    Err(format!(
                        "{required}; no {name} next to the running hakorune ({})",
                        directory.display()
                    ))
                }
            }
            Place::Unavailable => Err(required.to_owned()),
        }
    }

    /// The archive `name`, which must exist: a named directory without it is
    /// refused at that place, without looking anywhere else.
    pub(crate) fn existing_archive(&self, name: &str, required: &str) -> Result<PathBuf, String> {
        let archive = self.archive(name, required)?;
        if archive.is_file() {
            Ok(archive)
        } else {
            Err(format!("cannot open runtime archive {}: not found", archive.display()))
        }
    }

    /// The directory holding the existing archive `name`, for a child that
    /// takes a runtime directory (`ny-llvmc --nyrt`).
    pub(crate) fn directory_with(&self, name: &str, required: &str) -> Result<String, String> {
        let archive = self.existing_archive(name, required)?;
        Ok(archive
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .to_string_lossy()
            .into_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REQUIRED: &str = "requires an explicit runtime directory";

    #[test]
    fn named_relative_directory_becomes_absolute_on_receipt() {
        let resolved = RuntimeDirectoryV1::resolve_with(
            Some("rt"),
            Some(PathBuf::from("/work")),
            Some(PathBuf::from("/opt/hako/hakorune")),
        );
        assert_eq!(resolved.place, Place::Named(PathBuf::from("/work/rt")));
        assert_eq!(resolved.named(), Some(Path::new("/work/rt")));
    }

    #[test]
    fn default_is_the_directory_of_the_running_compiler() {
        let resolved = RuntimeDirectoryV1::resolve_with(
            None,
            Some(PathBuf::from("/work")),
            Some(PathBuf::from("/opt/hako/hakorune")),
        );
        assert_eq!(resolved.place, Place::Adjacent(PathBuf::from("/opt/hako")));
        assert_eq!(resolved.named(), None);
        assert_eq!(RuntimeDirectoryV1::resolve_with(None, None, None).place, Place::Unavailable);
    }

    #[test]
    fn archives_are_taken_only_where_resolved() {
        let directory = tempfile::tempdir().expect("runtime directory");
        std::fs::write(directory.path().join(LEGACY_RUNTIME_ARCHIVE), b"!<arch>\n").unwrap();
        let named = RuntimeDirectoryV1 { place: Place::Named(directory.path().to_path_buf()) };
        let adjacent = RuntimeDirectoryV1 { place: Place::Adjacent(directory.path().to_path_buf()) };

        assert_eq!(
            adjacent.existing_archive(LEGACY_RUNTIME_ARCHIVE, REQUIRED).unwrap(),
            directory.path().join(LEGACY_RUNTIME_ARCHIVE)
        );
        // A default without the archive asks for an explicit directory.
        let missing = adjacent.archive(LIFECYCLE_RUNTIME_ARCHIVE, REQUIRED).unwrap_err();
        assert!(missing.starts_with(REQUIRED), "{missing}");
        // A named directory without it is refused at that place.
        let broken = named.existing_archive(LIFECYCLE_RUNTIME_ARCHIVE, REQUIRED).unwrap_err();
        assert!(broken.starts_with("cannot open runtime archive"), "{broken}");
        assert!(broken.contains(&directory.path().display().to_string()), "{broken}");
        assert_eq!(
            RuntimeDirectoryV1::for_test(None).archive(LEGACY_RUNTIME_ARCHIVE, REQUIRED).unwrap_err(),
            REQUIRED
        );
    }
}
