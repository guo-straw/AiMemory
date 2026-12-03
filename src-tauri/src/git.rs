use std::process::Command;

pub(crate) fn command() -> Command {
    let command = Command::new("git");
    #[cfg(windows)]
    let command = {
        use std::os::windows::process::CommandExt;
        let mut command = command;
        command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        command
    };
    command
}

pub(crate) fn folder_repository(
    path: &std::path::Path,
    roots: &[crate::config::FolderRoot],
) -> Option<crate::code_context::CodeRepository> {
    let path = path.canonicalize().ok()?;
    let (entry, root) = roots
        .iter()
        .filter_map(|entry| {
            std::path::Path::new(&entry.path)
                .canonicalize()
                .ok()
                .map(|root| (entry, root))
        })
        .filter(|(_, root)| path.starts_with(root))
        .max_by_key(|(_, root)| root.components().count())?;
    let name = root
        .file_name()
        .unwrap_or(root.as_os_str())
        .to_string_lossy()
        .into_owned();
    Some(crate::code_context::CodeRepository {
        id: entry.id.clone(),
        name,
        remote: String::new(),
        root: root.display().to_string(),
        files: Vec::new(),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn folder_matching_prefers_most_specific_root() {
        let dir = tempfile::tempdir().unwrap();
        let nested = dir.path().join("nested");
        std::fs::create_dir(&nested).unwrap();
        let roots = vec![
            crate::config::FolderRoot {
                id: "folder-a".into(),
                path: dir.path().display().to_string(),
            },
            crate::config::FolderRoot {
                id: "folder-b".into(),
                path: nested.display().to_string(),
            },
        ];
        let found = super::folder_repository(&nested, &roots).unwrap();
        assert_eq!(
            found.root,
            nested.canonicalize().unwrap().display().to_string()
        );
        assert_ne!(
            found.id,
            super::folder_repository(dir.path(), &roots).unwrap().id
        );
    }
}
