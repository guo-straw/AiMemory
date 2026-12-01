use super::collect_rollouts;
use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    fs::File,
    io::{BufRead, BufReader, ErrorKind, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Mutex,
};

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct MemoryAccess {
    id: String,
    session_id: String,
    timestamp: DateTime<Utc>,
    server: String,
    tool: String,
    status: String,
    arguments: Value,
    result: Value,
    error: Value,
}

#[derive(Default)]
struct Rollout {
    offset: u64,
    session_id: String,
    calls: Vec<MemoryAccess>,
}

#[derive(Default)]
pub(crate) struct History {
    directory: PathBuf,
    rollouts: BTreeMap<PathBuf, Rollout>,
}

impl History {
    pub(crate) fn refresh(&mut self, directory: &Path) -> Result<Vec<MemoryAccess>, String> {
        if self.directory != directory {
            self.directory = directory.to_path_buf();
            self.rollouts.clear();
        }
        let home = match directory.file_name().and_then(|name| name.to_str()) {
            Some("sessions" | "archived_sessions") => directory.parent().unwrap_or(directory),
            _ => directory,
        };
        let sessions = home.join("sessions");
        let archived = home.join("archived_sessions");
        let mut paths = Vec::new();
        if sessions.is_dir() || archived.is_dir() {
            for folder in [sessions, archived].iter().filter(|folder| folder.is_dir()) {
                collect_rollouts(folder, &mut paths)?;
            }
        } else if directory.try_exists().map_err(|error| error.to_string())? {
            collect_rollouts(directory, &mut paths)?;
        }

        paths.sort_unstable_by(|left, right| {
            left.file_name()
                .cmp(&right.file_name())
                .then_with(|| left.cmp(right))
        });
        let visible: HashSet<_> = paths.iter().collect();
        self.rollouts.retain(|path, _| visible.contains(path));
        for path in &paths {
            self.rollouts
                .entry(path.clone())
                .or_default()
                .read(path)
                .map_err(|error| format!("{}：{error}", path.display()))?;
        }
        // Fork rollouts can replay older calls from their parent.
        let mut seen = HashSet::new();
        let mut calls: Vec<_> = paths
            .iter()
            .flat_map(|path| &self.rollouts[path].calls)
            .filter(|call| seen.insert(&call.id))
            .collect();
        calls.sort_unstable_by(|left, right| {
            right
                .timestamp
                .cmp(&left.timestamp)
                .then_with(|| left.id.cmp(&right.id))
        });
        Ok(calls.into_iter().cloned().collect())
    }
}

impl Rollout {
    fn read(&mut self, path: &Path) -> std::io::Result<()> {
        let mut file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        let length = file.metadata()?.len();
        if length == self.offset {
            return Ok(());
        }
        if length < self.offset {
            *self = Self::default();
        }
        file.seek(SeekFrom::Start(self.offset))?;
        let mut reader = BufReader::new(file);
        let mut line = Vec::new();
        loop {
            line.clear();
            let bytes = reader.read_until(b'\n', &mut line)?;
            if line.last() != Some(&b'\n') {
                return Ok(());
            }
            self.offset += bytes as u64;
            let Ok(text) = std::str::from_utf8(&line) else {
                continue;
            };
            if !text.contains("\"session_meta\"") && !text.contains("\"McpToolCall\"") {
                continue;
            }
            let Ok(mut event) = serde_json::from_str::<Value>(text) else {
                continue;
            };
            if event["type"] == "session_meta" && self.session_id.is_empty() {
                if let Some(id) = event["payload"]["id"].as_str() {
                    self.session_id = id.to_owned();
                }
            }
            if let Some(call) = memory_access(&self.session_id, &mut event) {
                self.calls.push(call);
            }
        }
    }
}

fn memory_access(session_id: &str, event: &mut Value) -> Option<MemoryAccess> {
    if session_id.is_empty()
        || event["type"] != "event_msg"
        || event["payload"]["type"] != "item_completed"
    {
        return None;
    }
    let timestamp = event["timestamp"].as_str()?.parse().ok()?;
    let item = &mut event["payload"]["item"];
    let server = item["server"].as_str()?;
    let tool = item["tool"].as_str()?;
    if item["type"] != "McpToolCall"
        || !matches!(server, "knowtrace" | "aimemory")
        || !matches!(
            tool,
            "search_memories" | "list_memory_sections" | "read_memory"
        )
    {
        return None;
    }
    Some(MemoryAccess {
        id: item["id"].as_str()?.to_owned(),
        session_id: session_id.to_owned(),
        timestamp,
        server: server.to_owned(),
        tool: tool.to_owned(),
        status: item["status"].as_str()?.to_owned(),
        arguments: item["arguments"].take(),
        result: item["result"].take(),
        error: item["error"].take(),
    })
}

#[tauri::command]
pub(crate) async fn memory_access_history(
    app: tauri::AppHandle,
    state: tauri::State<'_, crate::AppState>,
) -> Result<Vec<MemoryAccess>, String> {
    use tauri::Manager;

    let directory = state
        .settings
        .lock()
        .map_err(|error| error.to_string())?
        .config()
        .codex_directory
        .clone();
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<Mutex<History>>()
            .lock()
            .map_err(|error| error.to_string())?
            .refresh(Path::new(&directory))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[cfg(test)]
mod tests;
