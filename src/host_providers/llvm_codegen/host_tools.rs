//! The host tools an artifact is built with, resolved once by the runner.
//!
//! Each tool is the file the developer named (`NYASH_NY_LLVM_COMPILER`,
//! `HAKO_AOT_FFI_LIB`; a relative path is made absolute when received), else
//! the file with the tool's official name in the directory of the running
//! `hakorune` (`current_exe()`), else none. A runtime directory named
//! elsewhere does not move the tools. Nothing here reads `PATH`, the working
//! directory or a project root, and nothing searches a second place: a named
//! file that does not exist is refused where it points, and a missing default
//! asks for the tool to be placed there or named.

use std::path::{Path, PathBuf};

/// The backend driver's official file name.
const NY_LLVMC: &str = if cfg!(windows) { "ny-llvmc.exe" } else { "ny-llvmc" };

/// The backend FFI library's official file name for this host.
const FFI_LIBRARY: &str = if cfg!(target_os = "windows") {
    "hako_llvmc_ffi.dll"
} else if cfg!(target_os = "macos") {
    "libhako_llvmc_ffi.dylib"
} else {
    "libhako_llvmc_ffi.so"
};

/// The runner's one resolution, owned for the whole run and lent to the
/// selected output. Only [`HostToolsV1::resolve`] (the runner) and tests
/// construct one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HostToolsV1 {
    ny_llvmc: Place,
    ffi_library: Place,
    reports_on_stderr: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Place {
    /// The file the developer named, absolute.
    Named(PathBuf),
    /// The directory of the running `hakorune`.
    Adjacent(PathBuf),
    /// Neither could be determined.
    Unavailable,
}

struct Tool {
    label: &'static str,
    file_name: &'static str,
    env: &'static str,
}

const NY_LLVMC_TOOL: Tool = Tool { label: "ny-llvmc", file_name: NY_LLVMC, env: "NYASH_NY_LLVM_COMPILER" };
const FFI_LIBRARY_TOOL: Tool = Tool { label: "FFI library", file_name: FFI_LIBRARY, env: "HAKO_AOT_FFI_LIB" };

impl HostToolsV1 {
    /// Resolve once from the developer's explicit paths and the running
    /// compiler.
    pub(crate) fn resolve() -> Self {
        let cwd = std::env::current_dir().ok();
        let directory = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
        Self {
            ny_llvmc: Place::resolve(
                crate::config::env::ny_llvm_compiler_path().as_deref(),
                cwd.as_deref(),
                directory.as_deref(),
            ),
            ffi_library: Place::resolve(
                crate::config::env::aot_ffi_lib_path().as_deref(),
                cwd.as_deref(),
                directory.as_deref(),
            ),
            reports_on_stderr: false,
        }
    }

    /// The same tools for a run that starts what it builds: a child tool's own
    /// lines go to standard error, so standard output is the program's alone.
    pub(crate) fn reporting_on_stderr(&self) -> Self {
        Self { reports_on_stderr: true, ..self.clone() }
    }

    pub(crate) fn reports_on_stderr(&self) -> bool {
        self.reports_on_stderr
    }

    /// A test's tools, named as given; none is unavailable.
    #[cfg(test)]
    pub(crate) fn for_test(ny_llvmc: Option<&Path>, ffi_library: Option<&Path>) -> Self {
        let named = |path: Option<&Path>| path.map_or(Place::Unavailable, |path| Place::Named(path.to_path_buf()));
        Self { ny_llvmc: named(ny_llvmc), ffi_library: named(ffi_library), reports_on_stderr: false }
    }

    /// The tools the repository's own tests name explicitly: the developer's
    /// explicit paths, else the repository's release build output.
    #[cfg(test)]
    pub(crate) fn repository_for_test() -> Self {
        let release = Path::new(env!("CARGO_MANIFEST_DIR")).join("target/release");
        let named = |explicit: Option<String>, name: &str| {
            Place::Named(explicit.map_or_else(|| release.join(name), PathBuf::from))
        };
        Self {
            ny_llvmc: named(crate::config::env::ny_llvm_compiler_path(), NY_LLVMC),
            ffi_library: named(crate::config::env::aot_ffi_lib_path(), FFI_LIBRARY),
            reports_on_stderr: false,
        }
    }

    /// The `ny-llvmc` this run spawns.
    pub(crate) fn ny_llvmc(&self) -> Result<PathBuf, String> {
        self.ny_llvmc.existing(&NY_LLVMC_TOOL)
    }

    /// The FFI library this run opens, and the one a child `ny-llvmc` is
    /// told to open.
    pub(crate) fn ffi_library(&self) -> Result<PathBuf, String> {
        self.ffi_library.existing(&FFI_LIBRARY_TOOL)
    }
}

impl Place {
    fn resolve(named: Option<&str>, cwd: Option<&Path>, directory: Option<&Path>) -> Self {
        if let Some(named) = named {
            let path = Path::new(named);
            return Self::Named(match (path.is_absolute(), cwd) {
                (false, Some(cwd)) => cwd.join(path),
                _ => path.to_path_buf(),
            });
        }
        directory.map_or(Self::Unavailable, |directory| Self::Adjacent(directory.to_path_buf()))
    }

    fn existing(&self, tool: &Tool) -> Result<PathBuf, String> {
        let (path, missing) = match self {
            Self::Named(path) => (path.clone(), format!("{} not found: {} (named by {})", tool.label, path.display(), tool.env)),
            Self::Adjacent(directory) => {
                let path = directory.join(tool.file_name);
                let missing = format!(
                    "{} not found next to the running hakorune: {} (place it there or name it with {})",
                    tool.label,
                    path.display(),
                    tool.env
                );
                (path, missing)
            }
            Self::Unavailable => {
                return Err(format!(
                    "{} not found: the directory of the running hakorune is unknown (name it with {})",
                    tool.label, tool.env
                ))
            }
        };
        if path.is_file() {
            Ok(path)
        } else {
            Err(missing)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_relative_tool_becomes_absolute_on_receipt() {
        let place = Place::resolve(Some("tools/ny-llvmc"), Some(Path::new("/work")), Some(Path::new("/opt/hako")));
        assert_eq!(place, Place::Named(PathBuf::from("/work/tools/ny-llvmc")));
    }

    #[test]
    fn default_is_the_directory_of_the_running_compiler() {
        let place = Place::resolve(None, Some(Path::new("/work")), Some(Path::new("/opt/hako")));
        assert_eq!(place, Place::Adjacent(PathBuf::from("/opt/hako")));
        assert_eq!(Place::resolve(None, None, None), Place::Unavailable);
    }

    #[test]
    fn tools_are_taken_only_where_resolved() {
        let adjacent = tempfile::tempdir().expect("compiler directory");
        let elsewhere = tempfile::tempdir().expect("other directory");
        std::fs::write(adjacent.path().join(FFI_LIBRARY), b"").unwrap();
        std::fs::write(elsewhere.path().join(NY_LLVMC), b"").unwrap();
        let tools = HostToolsV1 {
            ny_llvmc: Place::Adjacent(adjacent.path().to_path_buf()),
            ffi_library: Place::Adjacent(adjacent.path().to_path_buf()),
            reports_on_stderr: false,
        };
        assert_eq!(tools.ffi_library().unwrap(), adjacent.path().join(FFI_LIBRARY));
        // A default without the tool does not look anywhere else.
        let missing = tools.ny_llvmc().unwrap_err();
        assert!(missing.starts_with("ny-llvmc not found next to the running hakorune"), "{missing}");
        // A named file that does not exist is refused where it points, even
        // when the default directory holds the tool.
        let broken = HostToolsV1 {
            ny_llvmc: Place::Named(adjacent.path().join("missing-ny-llvmc")),
            ffi_library: Place::Named(elsewhere.path().join(FFI_LIBRARY)),
            reports_on_stderr: false,
        };
        let error = broken.ffi_library().unwrap_err();
        assert!(error.starts_with("FFI library not found"), "{error}");
        assert!(error.contains(&elsewhere.path().display().to_string()), "{error}");
        assert!(broken.ny_llvmc().unwrap_err().contains("NYASH_NY_LLVM_COMPILER"));
        assert!(HostToolsV1::for_test(None, None).ffi_library().unwrap_err().contains("unknown"));
    }
}
