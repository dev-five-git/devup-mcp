//! The @devup-ui/react a validated file is built with.
use std::path::Path;

use devup_mcp_devup_ui::ui_validate::runtime_length::Installed;
use serde_json::Value;

/// The package a file under `root` resolves: the nearest node_modules above it,
/// up to the repository that holds the project. Whether it converts a number
/// read at runtime is read from what it ships - the `./scale` module the build
/// imports - rather than guessed from the version.
pub(super) fn installed(root: &str, file: &str) -> Option<Installed> {
    let root = std::fs::canonicalize(root).ok()?;
    let start = root.join(file);
    let start = start
        .parent()
        .filter(|dir| dir.starts_with(&root))
        .unwrap_or(&root);
    for dir in start.ancestors() {
        if let Some(found) = package(&dir.join("node_modules/@devup-ui/react/package.json")) {
            return Some(found);
        }
        if dir.join(".git").exists() {
            break;
        }
    }
    None
}

fn package(path: &Path) -> Option<Installed> {
    let package: Value = serde_json::from_slice(&std::fs::read(path).ok()?).ok()?;
    Some(Installed {
        version: package["version"].as_str()?.to_owned(),
        scales: package["exports"].get("./scale").is_some(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_installed_package_says_whether_it_scales() {
        let root = std::env::temp_dir().join(format!("runtime-length-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let write = |at: &str, body: &str| {
            let dir = root.join(at).join("node_modules/@devup-ui/react");
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("package.json"), body).unwrap();
        };
        std::fs::create_dir_all(root.join(".git")).unwrap();
        write("", r#"{"version":"1.0.44","exports":{".":{}}}"#);
        write("apps/new", r#"{"version":"1.1.2","exports":{".":{},"./scale":{}}}"#);
        std::fs::create_dir_all(root.join("apps/old/src")).unwrap();
        let root_path = root.to_str().unwrap();
        let new = installed(root_path, "apps/new/src/A.tsx").unwrap();
        assert_eq!((new.version.as_str(), new.scales), ("1.1.2", true));
        // A project inside the workspace finds the hoisted package above it.
        let old = installed(root.join("apps/old").to_str().unwrap(), "src/A.tsx").unwrap();
        assert_eq!((old.version.as_str(), old.scales), ("1.0.44", false));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
