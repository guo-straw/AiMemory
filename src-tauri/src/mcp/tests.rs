use super::*;
use crate::storage::{MemoryInput, RepositoryInput};
use std::process::Command;

fn fixture() -> tempfile::TempDir {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../dev-data/test-runs");
    fs::create_dir_all(&root).unwrap();
    tempfile::tempdir_in(root).unwrap()
}

fn memory(vault: &mut Vault, markdown: &str) -> String {
    let repository = vault
        .add_repository(RepositoryInput {
            name: "frontend-web".into(),
            remote: "git@github.com:aimemory-test/frontend-web.git".into(),
        })
        .unwrap();
    vault
        .save(MemoryInput {
            id: None,
            repository_id: repository.id,
            title: "任务进度改用轮询".into(),
            kind: "技术决策".into(),
            tags: vec!["测试".into()],
            markdown: markdown.into(),
            related_ids: Vec::new(),
            revision: None,
            source: Some("Codex · session-1 · turn-1".into()),
        })
        .unwrap()
        .summary
        .id
}

#[test]
fn reads_sections_evidence_and_full_without_changing_markdown() {
    let root = fixture();
    let mut vault = Vault::open(root.path()).unwrap();
    let body = "# 任务进度改用轮询\n\n## 结论\n\n每两秒查询一次。\n\n## 详细说明\n\n旧代理会缓冲 SSE。\n\n### 清理\n\n离开页面时停止。\n\n## 原文依据\n\n> 终态后停止查询。\n\n来源轮次 1\n";
    let id = memory(&mut vault, body);
    let sections = list_sections(&vault, &id).unwrap();
    assert_eq!(sections.sections.len(), 6);
    let saved = vault.read(&id).unwrap().markdown;
    let conclusion = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id: id.clone(),
            mode: ReadMode::Section,
            section: None,
        },
    )
    .unwrap();
    assert_eq!(conclusion.markdown, "## 结论\n\n每两秒查询一次。\n\n");
    assert!(!conclusion.markdown.contains("旧代理"));
    let detail = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id: id.clone(),
            mode: ReadMode::Section,
            section: Some("详细说明".into()),
        },
    )
    .unwrap();
    assert!(detail.markdown.contains("### 清理"));
    assert!(!detail.markdown.contains("## 原文依据"));
    let evidence = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id: id.clone(),
            mode: ReadMode::Evidence,
            section: None,
        },
    )
    .unwrap();
    assert_eq!(
        evidence.markdown.trim_end(),
        "## 原文依据\n\n> 终态后停止查询。\n\n来源轮次 1"
    );
    assert_eq!(
        evidence.source.as_deref(),
        Some("Codex · session-1 · turn-1")
    );
    let full = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id,
            mode: ReadMode::Full,
            section: None,
        },
    )
    .unwrap();
    assert_eq!(full.markdown, saved);
    assert!(full.markdown.starts_with(body));
}

#[test]
fn real_markdown_headings_exclude_code_blocks_and_include_setext_and_inline_text() {
    let root = fixture();
    let mut vault = Vault::open(root.path()).unwrap();
    let body = "结论\n====\n\n决定。\n\n```md\n## 原文依据\n这行是代码。\n```\n\n## **详细** `说明`\n\n内容。\n\n原文依据\n--------\n\n> 真正依据。\n";
    let id = memory(&mut vault, body);
    let sections = list_sections(&vault, &id).unwrap();
    assert_eq!(
        sections
            .sections
            .iter()
            .map(|s| s.title.as_str())
            .collect::<Vec<_>>(),
        vec!["结论", "详细 说明", "原文依据", "更新日志"]
    );
    let evidence = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id,
            mode: ReadMode::Evidence,
            section: None,
        },
    )
    .unwrap();
    assert_eq!(
        evidence.markdown.trim_end(),
        "原文依据\n--------\n\n> 真正依据。"
    );
}

#[test]
fn duplicate_heading_requires_section_id_and_unknown_section_is_an_error() {
    let root = fixture();
    let mut vault = Vault::open(root.path()).unwrap();
    let id = memory(&mut vault, "## 结论\n\n第一条。\n\n## 结论\n\n第二条。\n");
    let error = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id: id.clone(),
            mode: ReadMode::Section,
            section: None,
        },
    )
    .unwrap_err();
    assert!(error.contains("多个同名"));
    let second = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id: id.clone(),
            mode: ReadMode::Section,
            section: Some("section-2".into()),
        },
    )
    .unwrap();
    assert_eq!(second.markdown.trim_end(), "## 结论\n\n第二条。");
    assert!(read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id,
            mode: ReadMode::Evidence,
            section: None
        }
    )
    .unwrap_err()
    .contains("未找到章节"));
    assert!(list_sections(&vault, "not-found").is_err());
}

#[test]
fn headings_inside_evidence_quotes_and_lists_preserve_the_document_section() {
    let root = fixture();
    let mut vault = Vault::open(root.path()).unwrap();
    let body = "## 结论\n\n保留逐字依据。\n\n## 原文依据\n\n> ## copied heading\n> 原文仍在同一个引用中。\n>\n> ### nested heading\n> 更多依据。\n\n- ### list heading\n\n  列表正文仍属于依据。\n\n## 后续说明\n\n另一个文档章节。\n";
    let id = memory(&mut vault, body);
    let sections = list_sections(&vault, &id).unwrap();
    assert_eq!(
        sections
            .sections
            .iter()
            .map(|section| section.title.as_str())
            .collect::<Vec<_>>(),
        vec!["结论", "原文依据", "后续说明", "更新日志"]
    );
    let evidence = read_memory(
        &vault,
        ReadMemoryRequest {
            source_id: None,
            id,
            mode: ReadMode::Evidence,
            section: None,
        },
    )
    .unwrap();
    assert_eq!(evidence.markdown, "## 原文依据\n\n> ## copied heading\n> 原文仍在同一个引用中。\n>\n> ### nested heading\n> 更多依据。\n\n- ### list heading\n\n  列表正文仍属于依据。\n\n");
}

#[test]
fn current_git_repository_is_resolved_without_broadening_to_another_repository() {
    let root = fixture();
    assert!(Command::new("git")
        .arg("init")
        .arg(root.path())
        .output()
        .unwrap()
        .status
        .success());
    assert!(Command::new("git")
        .arg("-C")
        .arg(root.path())
        .args([
            "remote",
            "add",
            "origin",
            "git@github.com:aimemory-test/frontend-web.git"
        ])
        .output()
        .unwrap()
        .status
        .success());
    let repositories = vec![
        Repository {
            basis: "git".into(),
            root: None,
            id: "frontend-id".into(),
            name: "frontend-web".into(),
            remote: "https://github.com/aimemory-test/frontend-web".into(),
            memory_count: 5,
        },
        Repository {
            basis: "git".into(),
            root: None,
            id: "backend-id".into(),
            name: "task-api".into(),
            remote: "https://github.com/aimemory-test/task-api".into(),
            memory_count: 5,
        },
    ];
    assert_eq!(
        resolve_repository(&repositories, None, root.path())
            .unwrap()
            .id,
        "frontend-id"
    );
    assert_eq!(
        resolve_repository(&repositories, Some("task-api"), root.path())
            .unwrap()
            .id,
        "backend-id"
    );
    assert!(resolve_repository(&repositories, Some("missing"), root.path()).is_err());
    let empty = root.path().join("without-origin");
    fs::create_dir(&empty).unwrap();
    assert_eq!(
        resolve_repository(&repositories, None, &empty).unwrap().id,
        "frontend-id"
    );
    assert!(Command::new("git")
        .arg("init")
        .arg(&empty)
        .output()
        .unwrap()
        .status
        .success());
    assert!(resolve_repository(&repositories, None, &empty)
        .unwrap_err()
        .contains("没有 Git origin"));
}

#[test]
fn explicit_registered_folder_paths_survive_mode_change_and_use_nearest_root() {
    let dir = fixture();
    let root = dir.path().join("project");
    let child = root.join("nested");
    let inside = child.join("src");
    let similar = dir.path().join("project-other");
    fs::create_dir_all(&inside).unwrap();
    fs::create_dir_all(&similar).unwrap();
    let repo = |id: &str, name: &str, root: &Path| Repository {
        id: id.into(),
        name: name.into(),
        remote: String::new(),
        basis: "folder".into(),
        root: Some(root.canonicalize().unwrap().display().to_string()),
        memory_count: 0,
    };
    let repositories = vec![
        repo("folder-outer", "outer", &root),
        repo("folder-inner", "inner", &child),
    ];
    assert_eq!(
        resolve_repository(&repositories, Some(&root.display().to_string()), dir.path())
            .unwrap()
            .id,
        "folder-outer"
    );
    assert_eq!(
        resolve_repository(
            &repositories,
            Some(&inside.display().to_string()),
            dir.path()
        )
        .unwrap()
        .id,
        "folder-inner"
    );
    assert_eq!(
        resolve_repository(&repositories, Some("folder-outer"), dir.path())
            .unwrap()
            .id,
        "folder-outer"
    );
    assert!(resolve_repository(
        &repositories,
        Some(&similar.display().to_string()),
        dir.path()
    )
    .is_err());
    let dot_path = child.join("..").join("nested").join("src");
    assert_eq!(
        resolve_repository(
            &repositories,
            Some(&dot_path.display().to_string()),
            dir.path()
        )
        .unwrap()
        .id,
        "folder-inner"
    );
    let url = "https://github.com/example/repo";
    let mut misleading = repo("folder-url", url, &root);
    misleading.remote = url.into();
    let git = Repository {
        id: "git-id".into(),
        name: "git".into(),
        remote: url.into(),
        basis: "git".into(),
        root: None,
        memory_count: 0,
    };
    assert_eq!(
        resolve_repository(&[misleading.clone(), git], Some(url), dir.path())
            .unwrap()
            .id,
        "git-id"
    );
    assert!(resolve_repository(&[misleading], Some(url), dir.path()).is_err());
}

#[tokio::test]
async fn search_explicit_folder_path_reads_history_after_mode_switch_and_root_removal() {
    let dir = fixture();
    let project = dir.path().join("folder-project");
    let nested = project.join("src");
    let data = dir.path().join("data");
    let root = dir.path().join("vault");
    fs::create_dir_all(&nested).unwrap();
    fs::create_dir_all(&data).unwrap();
    let mut vault = Vault::open(&root).unwrap();
    let repository = vault
        .ensure_folder_repository("folder-history", &project.display().to_string())
        .unwrap();
    let saved = vault
        .save(MemoryInput {
            id: None,
            repository_id: repository.id.clone(),
            title: "历史目录检索".into(),
            kind: "测试".into(),
            tags: vec![],
            markdown: "## 结论\n历史目录记忆。".into(),
            related_ids: vec![],
            revision: None,
            source: None,
        })
        .unwrap();
    drop(vault);
    crate::pipeline::Pipeline::open(&root).unwrap();
    fs::write(
        data.join("workspace.json"),
        serde_json::to_vec(&json!({"root":root})).unwrap(),
    )
    .unwrap();
    let server = MemoryServer::new(Options {
        data_dir: data.clone(),
        cwd: dir.path().to_path_buf(),
    });
    for mode in ["git", "folder"] {
        let service = json!({"provider":"openai", "baseUrl":"https://api.openai.com/v1", "model":"unused", "hasApiKey":false});
        let config = json!({"chat":service,"embedding":service,"codexDirectory":dir.path().join("codex"),"repositoryMode":mode,"repositoryRoots":[]});
        fs::write(
            data.join("services.json"),
            serde_json::to_vec(&config).unwrap(),
        )
        .unwrap();
        let args: SearchArguments = serde_json::from_value(
            json!({"query":"历史目录检索","mode":"keyword","repository":nested}),
        )
        .unwrap();
        let result = server.search(args).await.unwrap();
        assert_eq!(result["results"][0]["id"], saved.summary.id);
    }
}

#[test]
fn server_guidance_describes_submission_receipts_and_compact_topic_protocol() {
    let root = fixture();
    let server = MemoryServer::new(Options {
        data_dir: root.path().to_path_buf(),
        cwd: root.path().to_path_buf(),
    });
    let info = server.get_info();
    let instructions = info.instructions.unwrap();
    for term in [
        "submit_memory",
        "receipt",
        "validation",
        "compactContext",
        "maxChars",
        "claim",
        "submit",
    ] {
        assert!(instructions.contains(term), "missing {term}");
    }
    let search = tools()
        .into_iter()
        .find(|tool| tool.name == "search_memories")
        .unwrap();
    let description = search.description.unwrap();
    assert!(description.contains("registered folder path"));
    assert!(description.contains("compactContext"));
}
