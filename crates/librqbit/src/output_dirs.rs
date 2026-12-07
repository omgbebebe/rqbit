use std::{
    ffi::OsStr,
    path::{Component, Path, PathBuf},
};

use anyhow::{Context, bail, ensure};
use serde::{Deserialize, Serialize};

/// A named base directory that torrents are allowed to be written under.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OutputDir {
    pub title: String,
    pub path: PathBuf,
}

/// Ensure `candidate` resolves to a location within one of `allowed_roots`.
///
/// When `allowed_roots` is empty there is no enforcement and `candidate` is
/// returned unchanged.
///
/// The candidate itself may not exist yet (e.g. a to-be-created subdir), so
/// the nearest existing ancestor is canonicalized (which resolves symlinks
/// and any `..` within it), and the remaining components are re-appended.
/// Lexically unresolved `..` components (i.e. ones whose parent doesn't
/// exist) are rejected, as is any candidate that resolves outside of all
/// allowed roots.
pub fn validate_within_allowed(
    allowed_roots: &[PathBuf],
    candidate: &Path,
) -> anyhow::Result<PathBuf> {
    if allowed_roots.is_empty() {
        return Ok(candidate.to_path_buf());
    }

    ensure!(
        candidate.is_absolute(),
        "path {} is not absolute",
        candidate.display()
    );

    let mut ancestor = candidate;
    let mut remaining: Vec<&OsStr> = Vec::new();
    while ancestor.symlink_metadata().is_err() {
        match ancestor.components().next_back() {
            Some(Component::Normal(name)) => {
                remaining.push(name);
                ancestor = ancestor
                    .parent()
                    .context("bug: normal component without parent")?;
            }
            Some(Component::CurDir) => {
                ancestor = ancestor.parent().context("bug: no parent")?;
            }
            Some(Component::ParentDir) => {
                bail!(
                    "path {} cannot be resolved: \"..\" escapes past a non-existing directory",
                    candidate.display()
                )
            }
            Some(Component::RootDir) | Some(Component::Prefix(_)) | None => {
                bail!("path {} has no existing ancestor", candidate.display())
            }
        }
    }

    let mut resolved = ancestor
        .canonicalize()
        .with_context(|| format!("error canonicalizing {}", ancestor.display()))?;
    for name in remaining.iter().rev() {
        resolved.push(name);
    }

    if !allowed_roots.iter().any(|root| resolved.starts_with(root)) {
        bail!(
            "path {} is outside of the allowed output directories",
            candidate.display()
        );
    }

    Ok(resolved)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (tempfile::TempDir, PathBuf) {
        let tmp = tempfile::TempDir::new().unwrap();
        let root = tmp.path().join("allowed");
        std::fs::create_dir_all(root.join("existing")).unwrap();
        let root = root.canonicalize().unwrap();
        (tmp, root)
    }

    #[test]
    fn empty_roots_allow_everything() {
        let resolved =
            validate_within_allowed(&[], Path::new("/nonexistent/anywhere/at/all")).unwrap();
        assert_eq!(resolved, PathBuf::from("/nonexistent/anywhere/at/all"));

        let resolved = validate_within_allowed(&[], Path::new("relative/path")).unwrap();
        assert_eq!(resolved, PathBuf::from("relative/path"));
    }

    #[test]
    fn allowed_root_itself_ok() {
        let (_tmp, root) = setup();
        let resolved = validate_within_allowed(std::slice::from_ref(&root), &root).unwrap();
        assert_eq!(resolved, root);
    }

    #[test]
    fn existing_subdir_ok() {
        let (_tmp, root) = setup();
        let resolved =
            validate_within_allowed(std::slice::from_ref(&root), &root.join("existing")).unwrap();
        assert_eq!(resolved, root.join("existing"));
    }

    #[test]
    fn nonexistent_nested_subdir_ok() {
        let (_tmp, root) = setup();
        let resolved =
            validate_within_allowed(std::slice::from_ref(&root), &root.join("a/b/c")).unwrap();
        assert_eq!(resolved, root.join("a/b/c"));
    }

    #[test]
    fn dotdot_escape_rejected() {
        let (_tmp, root) = setup();
        let res = validate_within_allowed(std::slice::from_ref(&root), &root.join("../evil"));
        assert!(res.is_err(), "expected error, got {res:?}");
    }

    #[test]
    fn absolute_path_outside_rejected() {
        let (tmp, root) = setup();
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        let res = validate_within_allowed(std::slice::from_ref(&root), &outside.join("sub"));
        assert!(res.is_err(), "expected error, got {res:?}");
    }

    #[test]
    fn relative_path_rejected() {
        let (_tmp, root) = setup();
        let res = validate_within_allowed(std::slice::from_ref(&root), Path::new("relative/dir"));
        assert!(res.is_err(), "expected error, got {res:?}");
    }

    #[cfg(unix)]
    #[test]
    fn symlink_inside_root_pointing_outside_rejected() {
        let (tmp, root) = setup();
        let outside = tmp.path().join("outside");
        std::fs::create_dir_all(&outside).unwrap();
        std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
        let res = validate_within_allowed(std::slice::from_ref(&root), &root.join("link/sub"));
        assert!(res.is_err(), "expected error, got {res:?}");
    }

    #[test]
    fn nested_dotdot_escape_rejected() {
        let (_tmp, root) = setup();
        let res = validate_within_allowed(std::slice::from_ref(&root), &root.join("a/../../.."));
        assert!(res.is_err(), "expected error, got {res:?}");
    }
}
