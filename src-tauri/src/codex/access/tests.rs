use super::*;
use serde_json::json;
use std::{fs, io::Write};

fn session(id: &str) -> Value {
    json!({"type":"session_meta","payload":{"id":id}})
}

fn call(id: &str, tool: &str, timestamp: &str, result: Value) -> Value {
    json!({
        "timestamp":timestamp,"type":"event_msg","payload":{
            "type":"item_completed","item":{
                "id":id,"type":"McpToolCall","server":"knowtrace","tool":tool,
                "status":"completed","arguments":{"query":"轮询"},"result":result
            }
        }
    })
}

#[test]
fn follows_new_calls_and_preserves_archived_results() {
    let home = tempfile::tempdir().unwrap();
    let sessions = home.path().join("sessions/2026/12/01");
    let archived = home.path().join("archived_sessions");
    fs::create_dir_all(&sessions).unwrap();
    fs::create_dir_all(&archived).unwrap();
    let active = sessions.join("rollout-2026-12-01-one.jsonl");
    let old = archived.join("rollout-2026-11-30-old.jsonl");

    let search = call(
        "call-search",
        "search_memories",
        "2026-11-30T12:00:00Z",
        json!({"content":[{"type":"text","text":"正文"}],"isError":false,
            "structuredContent":{"results":[{"id":"memory-1","title":"导出","summary":"改用轮询"}]}}),
    );
    let mut other = search.clone();
    other["payload"]["item"]["server"] = json!("unrelated");
    other["payload"]["item"]["id"] = json!("call-other");
    fs::write(&old, format!("{}\n{search}\n{other}\n", session("old"))).unwrap();
    let read = call(
        "call-read",
        "read_memory",
        "2026-12-01T12:00:00Z",
        json!({"structuredContent":{"id":"memory-1","markdown":"## 结论\n\n改用轮询"}}),
    );
    fs::write(&active, format!("{}\n{search}\n{read}", session("active"))).unwrap();

    let mut history = History::default();
    let rows = history.refresh(home.path()).unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].session_id, "old");
    assert_eq!(rows[0].arguments["query"], "轮询");
    assert_eq!(rows[0].result, search["payload"]["item"]["result"]);

    let mut file = fs::OpenOptions::new().append(true).open(&active).unwrap();
    writeln!(file).unwrap();
    drop(file);
    let rows = history.refresh(home.path()).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].id, "call-read");
    assert_eq!(
        rows[0].result["structuredContent"]["markdown"],
        "## 结论\n\n改用轮询"
    );
    assert_eq!(rows[1].session_id, "old");

    fs::rename(&active, archived.join(active.file_name().unwrap())).unwrap();
    let rows = history.refresh(home.path()).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(rows[0].session_id, "active");
}
