use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    sync::Arc,
};

use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use devup_mcp_figma::{DevupError, ErrorCode};
use rand::Rng;
use serde_json::json;
use sha2::{Digest, Sha256};

#[derive(Clone)]
pub struct OutputPolicy {
    roots: Arc<Vec<Arc<OutputRoot>>>,
}

struct OutputRoot {
    dir: Dir,
    /// The canonical location. Every path devup-mcp reports back is built from
    /// this, so a caller always learns where a file actually landed.
    display_path: PathBuf,
    /// The spelling this root was configured with, which may reach
    /// `display_path` through a symlink.
    ///
    /// On macOS that is the normal case rather than an edge case: `/tmp` and
    /// `/var` are symlinks into `/private`, and `std::env::temp_dir()` returns
    /// a path under `/var/folders`. A client then passes an `outputPath` under
    /// the same unresolved prefix it was given, which no longer shares a
    /// prefix with the canonicalised root. Keeping both spellings lets
    /// [`OutputPolicy::resolve`] accept either without loosening a single
    /// check: whatever remains after the prefix is stripped still goes through
    /// `normalize_relative_file`, which rejects `..`, absolute components and
    /// unsafe names, and symlinked ancestors inside the root are still
    /// refused by `reject_existing_symlink_ancestors`.
    requested_path: PathBuf,
}

#[derive(Clone)]
pub struct OutputTarget {
    root: Arc<OutputRoot>,
    relative_path: PathBuf,
    display_path: PathBuf,
}

pub struct OutputTransaction {
    staged: Vec<StagedOutput>,
    no_clobber: bool,
    targets: BTreeSet<PathBuf>,
}

struct StagedOutput {
    staged_fingerprint: FileFingerprint,
    remove_only: bool,
    immutable: bool,
    registry_hash: Option<Option<String>>,
    name: String,
    target: OutputTarget,
    temp_path: PathBuf,
    backup_path: Option<PathBuf>,
    backup_fingerprint: Option<FileFingerprint>,
    replaced: bool,
}

#[derive(Clone, PartialEq, Eq)]
struct FileFingerprint {
    bytes: u64,
    sha256: [u8; 32],
}

struct RollbackFailure {
    target_path: String,
    backup_path: Option<String>,
    operation: &'static str,
    message: String,
}

#[derive(Default)]
struct RollbackReport {
    failures: Vec<RollbackFailure>,
    recovery_paths: Vec<String>,
}

trait CommitHook {
    fn after_replacement(&mut self, _replaced: usize) -> std::io::Result<()> {
        Ok(())
    }

    fn before_restore(&mut self, _backup: &Path) -> std::io::Result<()> {
        Ok(())
    }
}

struct NoopCommitHook;

impl CommitHook for NoopCommitHook {}

impl OutputPolicy {
    pub fn from_roots(roots: Vec<PathBuf>) -> Result<Self, DevupError> {
        if roots.is_empty() {
            return Err(invalid_path(
                "At least one allowed output root is required.",
            ));
        }
        let mut opened = Vec::with_capacity(roots.len());
        for root in roots {
            let display_path = dunce::canonicalize(&root).map_err(|error| {
                invalid_path(format!("Cannot resolve the output root: {error}"))
            })?;
            if !display_path.is_dir() {
                return Err(invalid_path(
                    "The output root must be an existing directory.",
                ));
            }
            let dir = Dir::open_ambient_dir(&display_path, ambient_authority())
                .map_err(|error| invalid_path(format!("Cannot open the output root: {error}")))?;
            opened.push(Arc::new(OutputRoot {
                dir,
                display_path,
                requested_path: root,
            }));
        }
        Ok(Self {
            roots: Arc::new(opened),
        })
    }

    /// The root a relative `outputPath` lands in. Named so a caller can ask
    /// where it is allowed to work without first resolving a file inside it -
    /// `devup_skills` reports install state for the workspace, which is this
    /// directory and nowhere else.
    pub fn primary_root(&self) -> &Path {
        &self.roots[0].display_path
    }

    /// Puts relative paths under `projectRoot`, where the code that uses them
    /// goes. A path already written from the write root into that project is
    /// kept.
    pub fn place_in_project(
        &self,
        paths: &mut std::collections::BTreeMap<String, String>,
        project_root: Option<&str>,
    ) {
        let Some(project) = project_root
            .map(Path::new)
            .filter(|root| root.is_absolute())
        else {
            return;
        };
        let project = dunce::canonicalize(project).unwrap_or_else(|_| project.to_path_buf());
        for path in paths.values_mut() {
            let requested = Path::new(path.as_str());
            if requested.is_relative() && !self.primary_root().join(requested).starts_with(&project)
            {
                *path = project.join(requested).to_string_lossy().into_owned();
            }
        }
    }

    pub fn resolve(&self, requested: &str) -> Result<OutputTarget, DevupError> {
        let path = Path::new(requested);
        if requested.trim().is_empty() {
            return Err(invalid_path("outputPath must be a file path."));
        }

        let (root, relative_path) = if path.is_absolute() {
            self.roots
                .iter()
                .find_map(|root| {
                    // Either spelling of the root is accepted: the resolved
                    // one, and the one it was configured with. See
                    // `OutputRoot::requested_path` for why the two differ.
                    path.strip_prefix(&root.display_path)
                        .or_else(|_| path.strip_prefix(&root.requested_path))
                        .ok()
                        .map(|relative| (root.clone(), relative.to_path_buf()))
                })
                .ok_or_else(|| invalid_path("outputPath is outside the allowed root."))?
        } else {
            (self.roots[0].clone(), path.to_path_buf())
        };
        let relative_path = normalize_relative_file(&relative_path)?;
        reject_existing_symlink_ancestors(&root, &relative_path)?;
        let display_path = root.display_path.join(&relative_path);
        Ok(OutputTarget {
            root,
            relative_path,
            display_path,
        })
    }
}

impl OutputTransaction {
    pub fn new() -> Self {
        Self {
            staged: Vec::new(),
            no_clobber: false,
            targets: BTreeSet::new(),
        }
    }

    /// Opt in only for scaffold transactions; existing callers retain replacement behavior.
    pub fn refuse_existing(&mut self) {
        self.no_clobber = true;
    }

    /// Public assets may be reused byte-for-byte, but are never overwritten.
    pub fn stage_asset(
        &mut self,
        name: impl Into<String>,
        target: OutputTarget,
        contents: &[u8],
    ) -> Result<(), DevupError> {
        self.stage(name, target, contents)?;
        self.staged.last_mut().expect("staged asset").immutable = true;
        Ok(())
    }

    /// Registry updates are allowed during scaffold creation, but refuse stale state.
    pub fn stage_registry(
        &mut self,
        name: impl Into<String>,
        target: OutputTarget,
        contents: &[u8],
        expected_hash: Option<String>,
    ) -> Result<(), DevupError> {
        self.stage(name, target, contents)?;
        self.staged
            .last_mut()
            .expect("staged registry")
            .registry_hash = Some(expected_hash);
        Ok(())
    }

    /// Guarded deletion participates in the same backup/rollback transaction as writes.
    pub fn stage_remove(
        &mut self,
        name: impl Into<String>,
        target: OutputTarget,
        expected_hash: String,
    ) -> Result<(), DevupError> {
        self.stage_registry(name, target, b"", Some(expected_hash))?;
        self.staged.last_mut().expect("staged removal").remove_only = true;
        Ok(())
    }

    pub fn stage(
        &mut self,
        name: impl Into<String>,
        target: OutputTarget,
        contents: &[u8],
    ) -> Result<(), DevupError> {
        if !self.targets.insert(target.display_path.clone()) {
            return Err(invalid_path(
                "Two or more outputs cannot use the same file path.",
            ));
        }
        let parent = target
            .relative_path
            .parent()
            .unwrap_or_else(|| Path::new(""));
        target.root.dir.create_dir_all(parent).map_err(|error| {
            transaction_error(format!(
                "Cannot create the output parent directory: {error}"
            ))
        })?;
        reject_existing_symlink_ancestors(&target.root, &target.relative_path)?;
        let temp_path = unique_sibling(&target.relative_path, "tmp");
        let mut file = target
            .root
            .dir
            .open_with(&temp_path, OpenOptions::new().write(true).create_new(true))
            .map_err(|error| {
                transaction_error(format!("Cannot create the output staging file: {error}"))
            })?;
        if let Err(error) = file.write_all(contents).and_then(|()| file.sync_all()) {
            drop(file);
            let _ = target.root.dir.remove_file(&temp_path);
            return Err(transaction_error(format!(
                "Cannot write the output staging file: {error}"
            )));
        }
        drop(file);
        self.staged.push(StagedOutput {
            staged_fingerprint: FileFingerprint {
                bytes: contents.len() as u64,
                sha256: Sha256::digest(contents).into(),
            },
            remove_only: false,
            immutable: false,
            registry_hash: None,
            name: name.into(),
            target,
            temp_path,
            backup_path: None,
            backup_fingerprint: None,
            replaced: false,
        });
        Ok(())
    }

    pub fn commit(mut self) -> Result<BTreeMap<String, String>, DevupError> {
        self.commit_with_hook(&mut NoopCommitHook)
    }

    fn commit_with_hook(
        &mut self,
        hook: &mut impl CommitHook,
    ) -> Result<BTreeMap<String, String>, DevupError> {
        for output in &self.staged {
            reject_existing_symlink_ancestors(&output.target.root, &output.target.relative_path)?;
            match output
                .target
                .root
                .dir
                .symlink_metadata(&output.target.relative_path)
            {
                Ok(metadata) if metadata.file_type().is_symlink() || !metadata.is_file() => {
                    return Err(transaction_error(
                        "The output target must be a regular file or not exist yet.",
                    ));
                }
                Ok(_) if self.no_clobber && !output.immutable && output.registry_hash.is_none() => {
                    return Err(transaction_error(format!(
                        "Scaffold file collision: {} already exists.",
                        output.target.display_path.display()
                    )));
                }
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => {
                    return Err(transaction_error(format!(
                        "Cannot inspect the output target: {error}"
                    )));
                }
            }
            if let Some(expected) = &output.registry_hash {
                let actual = match fingerprint(&output.target.root, &output.target.relative_path) {
                    Ok(value) => Some(
                        value
                            .sha256
                            .iter()
                            .map(|byte| format!("{byte:02x}"))
                            .collect::<String>(),
                    ),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
                    Err(error) => {
                        return Err(transaction_error(format!(
                            "Cannot inspect asset registry: {error}"
                        )));
                    }
                };
                if &actual != expected {
                    return Err(transaction_error(
                        "Asset registry changed during export; retry against its current state.",
                    ));
                }
            }
        }

        let result = self.replace_all(hook);
        if let Err(error) = result {
            let rollback = self.rollback(hook);
            return if rollback.failures.is_empty() {
                Err(transaction_error(format!(
                    "The output transaction commit failed: {error}"
                )))
            } else {
                Err(transaction_rollback_error(error, rollback))
            };
        }

        for output in &mut self.staged {
            if let Some(backup) = output.backup_path.take() {
                let _ = output.target.root.dir.remove_file(backup);
            }
            output.backup_fingerprint = None;
        }
        Ok(self
            .staged
            .iter()
            .map(|output| {
                (
                    output.name.clone(),
                    output.target.display_path.to_string_lossy().into_owned(),
                )
            })
            .collect())
    }

    fn replace_all(&mut self, hook: &mut impl CommitHook) -> std::io::Result<()> {
        let mut replaced = 0;
        for output in &mut self.staged {
            if (self.no_clobber && output.registry_hash.is_none())
                || output.immutable
                || output.registry_hash == Some(None)
            {
                // Hard-link publication is atomic create-if-absent, unlike exists+rename.
                // The staging sibling is on the same filesystem and inside the held capability.
                let publication = output
                    .target
                    .root
                    .dir
                    .hard_link(
                        &output.temp_path,
                        &output.target.root.dir,
                        &output.target.relative_path,
                    )
                    .map_err(|error| {
                        std::io::Error::new(
                            error.kind(),
                            format!(
                                "Scaffold file collision or publication failure at {}: {error}",
                                output.target.display_path.display()
                            ),
                        )
                    });
                if let Err(error) = publication {
                    if output.immutable
                        && error.kind() == std::io::ErrorKind::AlreadyExists
                        && output
                            .target
                            .root
                            .dir
                            .symlink_metadata(&output.target.relative_path)?
                            .is_file()
                        && !output
                            .target
                            .root
                            .dir
                            .symlink_metadata(&output.target.relative_path)?
                            .file_type()
                            .is_symlink()
                        && fingerprint(&output.target.root, &output.target.relative_path)?
                            == fingerprint(&output.target.root, &output.temp_path)?
                    {
                        output.target.root.dir.remove_file(&output.temp_path)?;
                        continue;
                    }
                    return Err(error);
                }
                output.replaced = true;
                output.target.root.dir.remove_file(&output.temp_path)?;
                replaced += 1;
                hook.after_replacement(replaced)?;
                continue;
            }
            if output
                .target
                .root
                .dir
                .symlink_metadata(&output.target.relative_path)
                .is_ok()
            {
                let backup_path = unique_sibling(&output.target.relative_path, "bak");
                let fingerprint = fingerprint(&output.target.root, &output.target.relative_path)?;
                if let Some(Some(expected)) = &output.registry_hash {
                    let actual = fingerprint
                        .sha256
                        .iter()
                        .map(|byte| format!("{byte:02x}"))
                        .collect::<String>();
                    if &actual != expected {
                        return Err(std::io::Error::other(
                            "Guarded output changed during transaction commit",
                        ));
                    }
                }
                output.target.root.dir.rename(
                    &output.target.relative_path,
                    &output.target.root.dir,
                    &backup_path,
                )?;
                output.backup_path = Some(backup_path);
                output.backup_fingerprint = Some(fingerprint);
                verify_fingerprint(
                    &output.target.root,
                    output.backup_path.as_ref().unwrap(),
                    output.backup_fingerprint.as_ref().unwrap(),
                )?;
            }
            if output.remove_only {
                output.target.root.dir.remove_file(&output.temp_path)?;
                replaced += 1;
                hook.after_replacement(replaced)?;
                continue;
            }
            output.target.root.dir.hard_link(
                &output.temp_path,
                &output.target.root.dir,
                &output.target.relative_path,
            )?;
            output.replaced = true;
            output.target.root.dir.remove_file(&output.temp_path)?;
            replaced += 1;
            hook.after_replacement(replaced)?;
        }
        Ok(())
    }

    fn rollback(&mut self, hook: &mut impl CommitHook) -> RollbackReport {
        let mut report = RollbackReport::default();
        for output in self.staged.iter_mut().rev() {
            let target_path = output.target.display_path.to_string_lossy().into_owned();
            let mut replacement_removed = true;
            if output.replaced {
                let remove = verify_fingerprint(
                    &output.target.root,
                    &output.target.relative_path,
                    &output.staged_fingerprint,
                )
                .and_then(|()| {
                    output
                        .target
                        .root
                        .dir
                        .remove_file(&output.target.relative_path)
                });
                if let Err(error) = remove
                    && error.kind() != std::io::ErrorKind::NotFound
                {
                    replacement_removed = false;
                    report.failures.push(RollbackFailure {
                        target_path: target_path.clone(),
                        backup_path: output.backup_path.as_ref().map(|backup| {
                            output
                                .target
                                .root
                                .display_path
                                .join(backup)
                                .to_string_lossy()
                                .into_owned()
                        }),
                        operation: "remove-replacement",
                        message: error.to_string(),
                    });
                }
                output.replaced = false;
            }
            if let Some(backup) = output.backup_path.take() {
                let backup_display = output.target.root.display_path.join(&backup);
                let backup_path = backup_display.to_string_lossy().into_owned();
                let restore = if replacement_removed {
                    hook.before_restore(&backup).and_then(|()| {
                        if let Some(expected) = output.backup_fingerprint.as_ref() {
                            verify_fingerprint(&output.target.root, &backup, expected)?;
                        }
                        restore_backup(
                            &output.target.root,
                            &backup,
                            &output.target.relative_path,
                            output.backup_fingerprint.as_ref(),
                        )
                    })
                } else {
                    Err(std::io::Error::other(
                        "Did not restore the backup because the replacement target could not be removed.",
                    ))
                };
                if let Err(error) = restore {
                    report.recovery_paths.push(backup_path.clone());
                    report.failures.push(RollbackFailure {
                        target_path: target_path.clone(),
                        backup_path: Some(backup_path),
                        operation: "restore-backup",
                        message: error.to_string(),
                    });
                }
                output.backup_fingerprint = None;
            }
            if let Err(error) = output.target.root.dir.remove_file(&output.temp_path)
                && error.kind() != std::io::ErrorKind::NotFound
            {
                report.failures.push(RollbackFailure {
                    target_path,
                    backup_path: None,
                    operation: "remove-staging",
                    message: error.to_string(),
                });
            }
        }
        report
    }
}

impl Default for OutputTransaction {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for OutputTransaction {
    fn drop(&mut self) {
        for output in &mut self.staged {
            let _ = output.target.root.dir.remove_file(&output.temp_path);
            if let Some(backup) = output.backup_path.take() {
                let _ = output.target.root.dir.rename(
                    &backup,
                    &output.target.root.dir,
                    &output.target.relative_path,
                );
            }
            output.backup_fingerprint = None;
        }
    }
}

impl OutputTarget {
    /// Read through the held capability root, never through an ambient path.
    /// Reject links and non-files before reading and refuse (never truncate)
    /// inputs exceeding the caller's byte limit, including a growing file.
    pub fn read_bounded(&self, max_bytes: usize) -> Result<Vec<u8>, DevupError> {
        reject_existing_symlink_ancestors(&self.root, &self.relative_path)?;
        let metadata = self
            .root
            .dir
            .symlink_metadata(&self.relative_path)
            .map_err(|_| invalid_path("Cannot inspect the input PNG file."))?;
        if metadata.file_type().is_symlink() || !metadata.is_file() {
            return Err(invalid_path(
                "The input PNG must be a regular file, not a symlink or junction.",
            ));
        }
        let too_large = || {
            DevupError::new(
                ErrorCode::DevupFigmaResponseTooLarge,
                "The input PNG exceeds the compressed byte limit.",
                false,
            )
        };
        if metadata.len() > max_bytes as u64 {
            return Err(too_large());
        }
        // cap-std confines resolution to the held root even if an ancestor or
        // leaf is replaced between the checks and open.
        let file = self
            .root
            .dir
            .open(&self.relative_path)
            .map_err(|_| invalid_path("Cannot open the input PNG within the allowed root."))?;
        let metadata = file
            .metadata()
            .map_err(|_| invalid_path("Cannot inspect the opened input PNG."))?;
        if !metadata.is_file() {
            return Err(invalid_path("The input PNG must be a regular file."));
        }
        if metadata.len() > max_bytes as u64 {
            return Err(too_large());
        }
        let mut bytes = Vec::new();
        file.take((max_bytes as u64).saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|_| invalid_path("Cannot read the input PNG."))?;
        if bytes.len() > max_bytes {
            return Err(too_large());
        }
        Ok(bytes)
    }

    pub fn display_path(&self) -> &Path {
        &self.display_path
    }
}

fn normalize_relative_file(path: &Path) -> Result<PathBuf, DevupError> {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Normal(value) if safe_component(value) => normalized.push(value),
            Component::CurDir => {}
            Component::Normal(_) => {
                return Err(invalid_path("outputPath contains an unsafe file name."));
            }
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(invalid_path("outputPath cannot escape the allowed root."));
            }
        }
    }
    if normalized.as_os_str().is_empty() || normalized.file_name().is_none() {
        return Err(invalid_path("outputPath must be a file path."));
    }
    Ok(normalized)
}

fn safe_component(component: &OsStr) -> bool {
    let value = component.to_string_lossy();
    !value.is_empty() && !value.contains(':') && !value.contains('\0')
}

fn reject_existing_symlink_ancestors(
    root: &OutputRoot,
    relative_path: &Path,
) -> Result<(), DevupError> {
    let mut current = PathBuf::new();
    let parent = relative_path.parent().unwrap_or_else(|| Path::new(""));
    for component in parent.components() {
        current.push(component.as_os_str());
        match root.dir.symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(invalid_path(
                    "A symlink or junction in an outputPath ancestor is not allowed.",
                ));
            }
            Ok(metadata) if !metadata.is_dir() => {
                return Err(invalid_path("An outputPath ancestor is not a directory."));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => break,
            Err(error) => {
                return Err(invalid_path(format!(
                    "Cannot inspect an outputPath ancestor: {error}"
                )));
            }
        }
    }
    Ok(())
}

fn invalid_path(message: impl Into<String>) -> DevupError {
    DevupError::new(ErrorCode::DevupCodegenFailed, message, false)
}

fn transaction_error(message: impl Into<String>) -> DevupError {
    DevupError::new(ErrorCode::DevupCodegenFailed, message, false)
}

fn transaction_rollback_error(
    commit_error: std::io::Error,
    rollback: RollbackReport,
) -> DevupError {
    let failures = rollback
        .failures
        .into_iter()
        .map(|failure| {
            json!({
                "targetPath": failure.target_path,
                "backupPath": failure.backup_path,
                "operation": failure.operation,
                "message": failure.message
            })
        })
        .collect::<Vec<_>>();
    DevupError::with_details(
        ErrorCode::DevupCodegenFailed,
        format!("The output transaction commit and rollback both failed: {commit_error}"),
        false,
        json!({
            "phase": "rollback",
            "commitError": commit_error.to_string(),
            "rollback": {
                "complete": false,
                "failures": failures,
                "recoveryPaths": rollback.recovery_paths
            }
        }),
    )
}

fn fingerprint(root: &OutputRoot, relative_path: &Path) -> std::io::Result<FileFingerprint> {
    let mut file = root.dir.open(relative_path)?;
    let bytes = file.metadata()?.len();
    let mut hasher = Sha256::new();
    let mut buffer = [0_u8; 64 * 1024];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(FileFingerprint {
        bytes,
        sha256: hasher.finalize().into(),
    })
}

fn verify_fingerprint(
    root: &OutputRoot,
    relative_path: &Path,
    expected: &FileFingerprint,
) -> std::io::Result<()> {
    let observed = fingerprint(root, relative_path)?;
    if observed.bytes == expected.bytes && observed.sha256 == expected.sha256 {
        Ok(())
    } else {
        Err(std::io::Error::other(
            "The restored output's length or hash does not match the original backup.",
        ))
    }
}

fn restore_backup(
    root: &OutputRoot,
    backup: &Path,
    target: &Path,
    expected: Option<&FileFingerprint>,
) -> std::io::Result<()> {
    let mut source = root.dir.open(backup)?;
    let permissions = source.metadata()?.permissions();
    let mut restored = root
        .dir
        .open_with(target, OpenOptions::new().write(true).create_new(true))?;
    let copy_result = std::io::copy(&mut source, &mut restored)
        .and_then(|_| restored.sync_all())
        .and_then(|_| root.dir.set_permissions(target, permissions));
    drop(restored);
    if let Err(error) = copy_result {
        let _ = root.dir.remove_file(target);
        return Err(error);
    }
    if let Some(expected) = expected
        && let Err(error) = verify_fingerprint(root, target, expected)
    {
        let _ = root.dir.remove_file(target);
        return Err(error);
    }
    root.dir.remove_file(backup)
}

fn unique_sibling(target: &Path, kind: &str) -> PathBuf {
    let mut random = [0_u8; 16];
    rand::rng().fill_bytes(&mut random);
    let suffix = random
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    target
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(format!(".devup-{kind}-{suffix}"))
}

#[cfg(test)]
#[path = "output_tests.rs"]
mod tests;

#[cfg(test)]
mod project_path_tests {
    use super::OutputPolicy;
    use std::collections::BTreeMap;

    #[test]
    fn relative_asset_paths_are_under_the_project() {
        let root = std::env::temp_dir().join(format!("devup-asset-paths-{}", std::process::id()));
        let project = root.join("apps/front");
        std::fs::create_dir_all(&project).unwrap();
        let policy = OutputPolicy::from_roots(vec![root.clone()]).unwrap();
        let placed = |path: &str, project_root: Option<&str>| {
            let mut paths = BTreeMap::from([("icon".to_owned(), path.to_owned())]);
            policy.place_in_project(&mut paths, project_root);
            policy
                .resolve(&paths["icon"])
                .unwrap()
                .display_path()
                .to_path_buf()
        };
        let project_root = project.to_string_lossy().into_owned();
        let expected = dunce::canonicalize(&project)
            .unwrap()
            .join("public/icons/a.svg");
        let absolute = expected.to_string_lossy().into_owned();
        for path in [
            "public/icons/a.svg",
            "apps/front/public/icons/a.svg",
            &absolute,
        ] {
            assert_eq!(placed(path, Some(&project_root)), expected, "{path}");
        }
        assert_eq!(
            placed("public/icons/a.svg", None),
            policy.primary_root().join("public/icons/a.svg")
        );
        // Windows does not remove a folder that is still open
        drop(policy);
        std::fs::remove_dir_all(&root).unwrap();
    }
}
