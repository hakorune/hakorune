use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

/// The backend FFI library's official file name for this host.
const FFI_LIBRARY: &str = if cfg!(target_os = "windows") {
    "hako_llvmc_ffi.dll"
} else if cfg!(target_os = "macos") {
    "libhako_llvmc_ffi.dylib"
} else {
    "libhako_llvmc_ffi.so"
};

/// The FFI library this `ny-llvmc` opens: `HAKO_AOT_FFI_LIB` (the developer's
/// explicit path, or the one a parent `hakorune` pinned; a relative path is
/// made absolute when received), else the official name next to this
/// `ny-llvmc`. `PATH` and the working directory are not searched, and a named
/// file that does not exist is refused where it points.
pub(super) fn resolve_ffi_library() -> Result<PathBuf> {
    let named = std::env::var("HAKO_AOT_FFI_LIB")
        .ok()
        .map(|path| path.trim().to_owned())
        .filter(|path| !path.is_empty());
    let directory = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    resolve_ffi_library_with(
        named.as_deref(),
        std::env::current_dir().ok().as_deref(),
        directory.as_deref(),
    )
}

fn resolve_ffi_library_with(
    named: Option<&str>,
    cwd: Option<&Path>,
    directory: Option<&Path>,
) -> Result<PathBuf> {
    if let Some(named) = named {
        let path = match (Path::new(named).is_absolute(), cwd) {
            (false, Some(cwd)) => cwd.join(named),
            _ => PathBuf::from(named),
        };
        if !path.is_file() {
            bail!("FFI library not found: {} (named by HAKO_AOT_FFI_LIB)", path.display());
        }
        return Ok(path);
    }
    let Some(directory) = directory else {
        bail!("FFI library not found: the directory of the running ny-llvmc is unknown (name it with HAKO_AOT_FFI_LIB)");
    };
    let path = directory.join(FFI_LIBRARY);
    if !path.is_file() {
        bail!(
            "FFI library not found next to the running ny-llvmc: {} (place it there or name it with HAKO_AOT_FFI_LIB)",
            path.display()
        );
    }
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::{resolve_ffi_library_with, FFI_LIBRARY};

    #[test]
    fn ffi_library_is_taken_only_where_resolved() {
        let adjacent = tempfile_dir("adjacent");
        let elsewhere = tempfile_dir("elsewhere");
        std::fs::write(adjacent.join(FFI_LIBRARY), b"").unwrap();
        assert_eq!(
            resolve_ffi_library_with(None, None, Some(&adjacent)).unwrap(),
            adjacent.join(FFI_LIBRARY)
        );
        // A default without the library does not look anywhere else.
        let missing = resolve_ffi_library_with(None, Some(&adjacent), Some(&elsewhere)).unwrap_err();
        assert!(missing.to_string().starts_with("FFI library not found next to the running ny-llvmc"));
        // A named file that does not exist is refused where it points, even
        // when the adjacent library exists.
        let broken = resolve_ffi_library_with(Some("missing.so"), Some(&elsewhere), Some(&adjacent))
            .unwrap_err()
            .to_string();
        assert!(broken.contains(&elsewhere.join("missing.so").display().to_string()), "{broken}");
        // A relative name is made absolute against the working directory.
        assert_eq!(
            resolve_ffi_library_with(Some(FFI_LIBRARY), Some(&adjacent), None).unwrap(),
            adjacent.join(FFI_LIBRARY)
        );
        let _ = std::fs::remove_dir_all(adjacent);
        let _ = std::fs::remove_dir_all(elsewhere);
    }

    fn tempfile_dir(label: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ny-llvmc-ffi-{label}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
