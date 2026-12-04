use super::{Tokens, UsageRecord};
use chrono::{DateTime, Utc};
use rusqlite::{Connection, OpenFlags};
use std::{fs, io, path::Path};

pub(super) fn revision(source: &str, path: &Path) -> Result<String, String> {
    let files = match source {
        "minimax" => vec![path.to_owned(), path.with_extension("sqlite-wal")],
        "gemini" => entries(&path.join("tmp"))?
            .into_iter()
            .map(|entry| entries(&entry.path().join("chats")))
            .collect::<Result<Vec<_>, _>>()?
            .into_iter()
            .flatten()
            .map(|entry| entry.path())
            .collect(),
        _ => [entries(&path.join("conversations"))?, entries(path)?]
            .into_iter()
            .flatten()
            .map(|entry| entry.path())
            .filter(|file| {
                file.extension()
                    .is_some_and(|ext| ext == "db" || ext == "db-wal")
            })
            .collect(),
    };
    let mut entries = files
        .into_iter()
        .filter_map(|file| {
            let metadata = file.metadata().ok()?;
            Some((file, metadata.len(), metadata.modified().ok()?))
        })
        .collect::<Vec<_>>();
    entries.sort_unstable();
    Ok(blake3::hash(format!("{path:?}:{entries:?}").as_bytes())
        .to_hex()
        .to_string())
}

pub(super) struct Batch {
    pub id: String,
    pub title: String,
    pub parent: String,
    pub records: Vec<UsageRecord>,
}

impl Batch {
    fn add(&mut self, update: Update<'_>) {
        let Update {
            id,
            line,
            client,
            project,
            file,
            at,
            model,
            turn,
            tokens,
        } = update;
        self.records.push(UsageRecord {
            id: format!("{client}:{}:{id}", self.id),
            client: client.into(),
            thread_id: format!("{client}:{}", self.id),
            turn_id: turn,
            at,
            model,
            provider: String::new(),
            tier: String::new(),
            project: project.into(),
            role: if self.parent.is_empty() {
                "main"
            } else {
                "agent"
            }
            .into(),
            tokens,
            cost: None,
            file: file.display().to_string(),
            line,
            basis: "native-session".into(),
        });
    }
}

struct Update<'a> {
    id: String,
    line: i64,
    client: &'a str,
    project: &'a str,
    file: &'a Path,
    at: i64,
    model: String,
    turn: String,
    tokens: Tokens,
}

pub(super) fn read(source: &str, path: &Path) -> Result<Vec<Batch>, String> {
    match source {
        "minimax" => minimax(path),
        "gemini" => gemini(path),
        _ => antigravity(source, path),
    }
}

fn minimax(path: &Path) -> Result<Vec<Batch>, String> {
    if !path.try_exists().map_err(|e| e.to_string())? {
        return Ok(Vec::new());
    }
    let db = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map_err(|e| e.to_string())?;
    let mut query = db.prepare("SELECT s.session_id,COALESCE(s.title,''),COALESCE(s.parent_session_id,''),
            COALESCE(NULLIF(s.project_workspace_dir,''),s.workspace_dir,''),u.id,COALESCE(u.turn_id,''),
            COALESCE(u.model,''),u.ts,u.input_tokens,u.cache_read_tokens,u.cache_write_tokens,u.output_tokens,u.reasoning_tokens
         FROM local_runtime_token_usage u JOIN local_runtime_sessions s USING(session_id)
         ORDER BY s.session_id,u.id").map_err(|e| e.to_string())?;
    let rows = query
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
                row.get::<_, i64>(4)?,
                row.get::<_, String>(5)?,
                row.get::<_, String>(6)?,
                row.get::<_, i64>(7)?,
                Tokens {
                    input: row.get::<_, i64>(8)? + row.get::<_, i64>(9)? + row.get::<_, i64>(10)?,
                    cached: Some(row.get(9)?),
                    cache_write: row.get(10)?,
                    output: row.get(11)?,
                    reasoning: Some(row.get(12)?),
                },
            ))
        })
        .map_err(|e| e.to_string())?;
    let mut batches: Vec<Batch> = Vec::new();
    for row in rows {
        let (session, title, parent, project, line, turn, model, at, mut tokens) =
            row.map_err(|e| e.to_string())?;
        if Path::new(&project)
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with("knowtrace-minimax-"))
        {
            continue;
        }
        if tokens
            .reasoning
            .is_some_and(|thinking| thinking > tokens.output)
        {
            tokens.reasoning = None;
        }
        if batches.last().is_none_or(|batch| batch.id != session) {
            batches.push(Batch {
                id: session,
                title,
                parent,
                records: Vec::new(),
            });
        }
        batches.last_mut().unwrap().add(Update {
            id: line.to_string(),
            line,
            client: "minimax",
            project: &project,
            file: path,
            at,
            model,
            turn,
            tokens,
        });
    }
    Ok(batches)
}

fn gemini(path: &Path) -> Result<Vec<Batch>, String> {
    let mut batches = Vec::new();
    for project in entries(&path.join("tmp"))? {
        let project = project.path();
        let cwd = fs::read_to_string(project.join(".project_root")).unwrap_or_default();
        for entry in entries(&project.join("chats"))? {
            let file = entry.path();
            let jsonl = file.extension().is_some_and(|ext| ext == "jsonl");
            if !jsonl && !file.extension().is_some_and(|ext| ext == "json") {
                continue;
            }
            let text = fs::read_to_string(&file).map_err(|e| e.to_string())?;
            let Some((id, messages)) = crate::external_sessions::gemini_messages(&text, jsonl)
            else {
                continue;
            };
            let mut batch = Batch {
                id,
                title: String::new(),
                parent: String::new(),
                records: Vec::new(),
            };
            let mut turn = String::new();
            for (index, msg) in messages.iter().enumerate() {
                let Some(id) = msg["id"].as_str() else {
                    continue;
                };
                if msg["type"] == "user" {
                    turn = id.into();
                    continue;
                }
                if msg["type"] != "gemini" {
                    continue;
                }
                let usage = &msg["tokens"];
                let Some((input, output)) = usage["input"].as_i64().zip(usage["output"].as_i64())
                else {
                    continue;
                };
                let Some(at) = msg["timestamp"]
                    .as_str()
                    .and_then(|s| s.parse::<DateTime<Utc>>().ok())
                else {
                    continue;
                };
                let reasoning = usage["thoughts"].as_i64();
                batch.add(Update {
                    id: id.into(),
                    line: index as i64 + 1,
                    client: "gemini",
                    project: cwd.trim(),
                    file: &file,
                    at: at.timestamp_millis(),
                    model: msg["model"].as_str().unwrap_or_default().into(),
                    turn: turn.clone(),
                    tokens: Tokens {
                        input: input + usage["tool"].as_i64().unwrap_or_default(),
                        output: output + reasoning.unwrap_or_default(),
                        cached: usage["cached"].as_i64(),
                        reasoning,
                        cache_write: 0,
                    },
                });
            }
            batches.push(batch);
        }
    }
    Ok(batches)
}

fn entries(path: &Path) -> Result<Vec<fs::DirEntry>, String> {
    match fs::read_dir(path) {
        Ok(entries) => entries
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| e.to_string()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.to_string()),
    }
}

fn antigravity(source: &str, path: &Path) -> Result<Vec<Batch>, String> {
    let mut batches = Vec::new();
    for session in crate::antigravity_sessions::read(path, None)? {
        let mut batch = Batch {
            id: session.id,
            title: session.title,
            parent: session.parent,
            records: Vec::new(),
        };
        let mut turn = String::new();
        for step in session.steps {
            if step.kind == 14 {
                turn = step.index.to_string();
                continue;
            }
            if let Some((tokens, at)) = step.tokens.zip(step.at) {
                batch.add(Update {
                    id: step.index.to_string(),
                    line: step.index + 1,
                    client: source,
                    project: &session.cwd,
                    file: &session.file,
                    at: at.timestamp_millis(),
                    model: String::new(),
                    turn: turn.clone(),
                    tokens,
                });
            }
        }
        batches.push(batch);
    }
    Ok(batches)
}
