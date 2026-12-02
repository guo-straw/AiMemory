use super::*;
use crate::{
    config::{ServiceCredentials, ServiceKind},
    search::{service_key, SearchEngine, SearchMode, SearchRequest},
};

#[tokio::test]
#[ignore = "生成 0.2.9 真实问题回放报告，可在稳定版重放基线"]
async fn knowtrace_029_search_replay() {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/knowtrace-0.2.9-search.json"
    ))
    .unwrap();
    let fixture = tempfile::TempDir::new().unwrap();
    let root = fixture.path();
    let mut vault = Vault::open(root).unwrap();
    let mut repositories = std::collections::BTreeMap::new();
    for name in ["product", "other"] {
        repositories.insert(
            name,
            vault
                .add_repository(RepositoryInput {
                    name: name.into(),
                    remote: format!("https://example.invalid/replay/{name}.git"),
                })
                .unwrap(),
        );
    }
    for memory in corpus["memories"].as_array().unwrap() {
        let id = memory["id"].as_str().unwrap();
        let repo = &repositories[memory["repository"].as_str().unwrap()];
        let meta = json!({
            "id": id,
            "title": memory["title"],
            "repository_id": repo.id,
            "conclusion_state": memory["state"].as_str().unwrap_or("current"),
            "superseded_by": memory["supersededBy"],
            "retention_state": if memory["forgotten"] == true { "forgotten" } else { "active" },
        });
        let path = root.join(&repo.id).join(format!("{id}.md"));
        let content = format!(
            "---\n{}---\n## 结论\n\n{}\n\n## 原文依据\n\n> {}\n",
            serde_yaml_ng::to_string(&meta).unwrap(),
            memory["conclusion"].as_str().unwrap(),
            memory["evidence"].as_str().unwrap(),
        );
        fs::write(path, content).unwrap();
    }
    vault.refresh().unwrap();
    let mut pipeline = Pipeline::open(root).unwrap();
    let live = std::env::var_os("AIMEMORY_029_MODEL_CONFIG").map(|path| {
        SettingsStore::load(Path::new(&path), root.join("codex"))
            .unwrap()
            .credentials(ServiceKind::Embedding)
            .unwrap()
    });
    if let Some(service) = &live {
        let key = service_key(service);
        pipeline.sync_embeddings(&vault, &key, true).unwrap();
        while let Some(job) = pipeline.next_embedding().unwrap() {
            let result = vector(service, &job.content).await;
            pipeline.embedding_complete(&job, Ok(result)).unwrap();
        }
    }
    let engine = SearchEngine::open(root).unwrap();
    let mut cases = Vec::new();
    for case in corpus["cases"].as_array().unwrap() {
        let query = case["query"].as_str().unwrap();
        let request = SearchRequest {
            query: query.into(),
            repository_id: Some(repositories["product"].id.clone()),
            mode: if live.is_some() {
                SearchMode::Auto
            } else {
                SearchMode::Keyword
            },
            ..Default::default()
        };
        let mut raw_cosine = Vec::new();
        let result = if let Some(service) = &live {
            let key = service_key(service);
            let query_vector = vector(service, query).await;
            let db = rusqlite::Connection::open(root.join(".aimemory/pipeline.sqlite")).unwrap();
            let hash = blake3::hash(format!("{key}\n{query}").as_bytes())
                .to_hex()
                .to_string();
            let bytes = query_vector
                .vector
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect::<Vec<_>>();
            db.execute("INSERT INTO query_vectors(cache_key,owner,expires_at,vector,dimensions) VALUES(?1,'replay-029',0,?2,?3)",
                rusqlite::params![hash, bytes, query_vector.vector.len() as i64]).unwrap();
            let mut statement = db
                .prepare("SELECT memory_id,vector FROM embeddings WHERE vector IS NOT NULL")
                .unwrap();
            let rows = statement
                .query_map([], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, Vec<u8>>(1)?))
                })
                .unwrap();
            for row in rows {
                let (id, raw) = row.unwrap();
                let values = raw
                    .chunks_exact(4)
                    .map(|v| f32::from_le_bytes(v.try_into().unwrap()))
                    .collect::<Vec<_>>();
                let norm = |numbers: &[f32]| {
                    numbers
                        .iter()
                        .map(|value| f64::from(*value).powi(2))
                        .sum::<f64>()
                        .sqrt()
                };
                let dot = values
                    .iter()
                    .zip(&query_vector.vector)
                    .map(|(a, b)| f64::from(*a) * f64::from(*b))
                    .sum::<f64>();
                raw_cosine.push(
                    json!({"id":id,"score":dot / norm(&values) / norm(&query_vector.vector)}),
                );
            }
            raw_cosine.sort_by(|a, b| {
                b["score"]
                    .as_f64()
                    .unwrap()
                    .total_cmp(&a["score"].as_f64().unwrap())
            });
            engine
                .search_with(request, Some(key), || {
                    panic!("live responses were cached before search")
                })
                .await
                .unwrap()
        } else {
            engine
                .search_with(request, None, || {
                    panic!("offline replay cannot request credentials")
                })
                .await
                .unwrap()
        };
        let expected = case["expected"].as_array().unwrap();
        let ids: Vec<_> = result.results.iter().map(|hit| &hit.memory.id).collect();
        let hit = |take: usize| {
            if expected.is_empty() {
                ids.is_empty()
            } else {
                ids.iter()
                    .take(take)
                    .any(|id| expected.iter().any(|e| e.as_str() == Some(id.as_str())))
            }
        };
        cases.push(json!({
            "case": case["id"],
            "split": case["split"],
            "expected": expected,
            "hits": ids,
            "hitAt1": hit(1),
            "hitAt5": hit(5),
            "localMs": result.local_search_ms,
            "remoteRequests": result.remote_requests,
            "contextBytes": serde_json::to_vec(&result).unwrap().len(),
            "rawCosine": raw_cosine,
            "results": result.results.iter().map(|hit| serde_json::to_value(hit).unwrap())
                 .map(|v| json!({"id":v["id"],"tier":v["matchTier"],"score":v["score"]}))
                 .collect::<Vec<_>>(),
        }));
    }
    let report = json!({"caseCount":cases.len(),"cases":cases});
    if let Some(path) = std::env::var_os("AIMEMORY_029_SEARCH_REPORT") {
        fs::write(path, serde_json::to_vec_pretty(&report).unwrap()).unwrap();
    }
    for split in ["tuning", "holdout"] {
        let group: Vec<_> = cases.iter().filter(|c| c["split"] == split).collect();
        let correct = group.iter().filter(|c| c["hitAt5"] == true).count();
        println!("{split}: {correct}/{} cases correct at five", group.len());
    }
    assert_eq!(cases.len(), 30);
}

async fn vector(service: &ServiceCredentials, content: &str) -> EmbeddingResult {
    let path = PathBuf::from(std::env::var_os("AIMEMORY_029_MODEL_CACHE").unwrap());
    fs::create_dir_all(&path).unwrap();
    let key = blake3::hash(format!("{}\n{content}", service_key(service)).as_bytes()).to_hex();
    let path = path.join(format!("{key}.json"));
    if path.is_file() {
        let saved: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        return EmbeddingResult {
            vector: serde_json::from_value(saved["vector"].clone()).unwrap(),
            usage: serde_json::from_value(saved["usage"].clone()).unwrap(),
            latency_ms: 0,
        };
    }
    let result = crate::model_api::embed(service, content).await.unwrap();
    fs::write(path, serde_json::to_vec(&result).unwrap()).unwrap();
    result
}

#[tokio::test]
#[ignore = "生成跨会话候选与落盘回放报告"]
async fn knowtrace_029_archive_candidate_replay() {
    let corpus: Value = serde_json::from_str(include_str!(
        "../../../tests/fixtures/knowtrace-0.2.9-search.json"
    ))
    .unwrap();
    let fixture = tempfile::TempDir::new().unwrap();
    let root = fixture.path();
    let mut vault = Vault::open(root).unwrap();
    let repository = vault
        .add_repository(RepositoryInput {
            name: "product".into(),
            remote: "https://example.invalid/replay/product.git".into(),
        })
        .unwrap();
    for memory in corpus["archiveSeeds"].as_array().unwrap() {
        let id = memory["id"].as_str().unwrap();
        let date = format!("2026-11-{:02}T00:00:00Z", memory["order"].as_u64().unwrap());
        let meta = json!({
            "id": id, "title": memory["title"], "repository_id": repository.id,
            "codex_source_id": format!("first-{id}"), "codex_turn_id": format!("turn-{id}"),
            "codex_session_id": format!("session-{id}"), "code_paths": memory["files"],
            "updated_at": date,
        });
        let content = format!(
            "---\n{}---\n## 结论\n\n{}\n",
            serde_yaml_ng::to_string(&meta).unwrap(),
            memory["summary"].as_str().unwrap()
        );
        fs::write(root.join(&repository.id).join(format!("{id}.md")), content).unwrap();
    }
    vault.refresh().unwrap();
    let mut pipeline = Pipeline::open(root).unwrap();
    let live = std::env::var_os("AIMEMORY_029_MODEL_CONFIG").map(|path| {
        SettingsStore::load(Path::new(&path), root.join("codex"))
            .unwrap()
            .credentials(ServiceKind::Chat)
            .unwrap()
    });
    let mut cases = Vec::new();
    let mut planned = Vec::new();
    for case in corpus["archiveCases"].as_array().unwrap() {
        let id = case["id"].as_str().unwrap();
        let turn: crate::codex::CodexTurn = serde_json::from_value(json!({
            "sourceId": id, "sessionId": "new-session", "turnId": id,
            "completedAt": "2026-12-01T00:00:00Z", "cwd": root,
            "repositoryRemote": repository.remote, "repositoryName": repository.name,
            "userText": case["user"], "assistantText": case["assistant"], "sessionPath": root.join(format!("session-{id}.jsonl")),
            "codeRepositories": [{"id": repository.id, "name": repository.name, "remote": repository.remote, "root": root, "files": case["files"]}]
        })).unwrap();
        let topics = pipeline.archive_topics(&turn).unwrap();
        let included = case["expected"].as_str().map(|id| {
            topics
                .iter()
                .any(|topic| topic.id == id && topic.can_update)
        });
        cases.push(json!({"id":id,"expected":case["expected"],"split":case["split"],
            "operation":case["operation"],"candidateIncluded":included, "topics":topics.iter().map(|topic| &topic.id).collect::<Vec<_>>() }));
        if let Some(service) = &live {
            let path = PathBuf::from(std::env::var_os("AIMEMORY_029_MODEL_CACHE").unwrap());
            fs::create_dir_all(&path).unwrap();
            let request = json!({
                "model":service.model, "endpoint":service.base_url, "user":turn.user_text, "assistant":turn.assistant_text,
                "repos":turn.repositories().iter().map(|repo| (&repo.id, &repo.files)).collect::<Vec<_>>(), "topics":topics,
                "prompt":crate::model_api::EXTRACTION_PROMPT
            });
            let key = blake3::hash(request.to_string().as_bytes()).to_hex();
            let path = path.join(format!("archive-{key}.json"));
            let cached = path.is_file();
            let extraction: crate::model_api::ChatExtraction = if cached {
                serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
            } else {
                match crate::model_api::chat_extract(service, &turn, &topics).await {
                    Ok(result) => {
                        fs::write(path, serde_json::to_vec(&result).unwrap()).unwrap();
                        result
                    }
                    Err(error) => {
                        cases.last_mut().unwrap()["error"] = json!(error.to_string());
                        continue;
                    }
                }
            };
            planned.push((cases.len() - 1, turn, extraction, cached));
        }
        assert!(topics.len() <= 16);
    }
    for (index, turn, extraction, cached) in planned {
        let row = &mut cases[index];
        let target = extraction
            .memories
            .first()
            .and_then(|memory| memory.target_id.as_deref());
        let correct = extraction.memories.len() == 1 && target == row["expected"].as_str();
        row["selectedTarget"] = json!(target);
        row["selectedOp"] = json!(extraction.memories.first().and_then(|memory| memory.op));
        row["modelCorrect"] = json!(correct);
        row["requestCached"] = json!(cached);
        row["usage"] = json!(extraction.usage);
        pipeline
            .ingest(
                Path::new(&turn.session_path),
                &Default::default(),
                std::slice::from_ref(&turn),
            )
            .unwrap();
        pipeline.mark_extracting(&turn.source_id).unwrap();
        pipeline
            .extraction_complete(&turn.source_id, &extraction)
            .unwrap();
        pipeline.materialize(&mut vault).unwrap();
        let records = vault.memories_for_session(&turn.session_id).unwrap();
        let landed = records
            .iter()
            .filter_map(|summary| {
                let record = vault.read(&summary.id).unwrap();
                record
                    .evidence_sources
                    .iter()
                    .any(|source| source.source_id == turn.source_id)
                    .then_some(summary.id.as_str())
            })
            .collect::<Vec<_>>();
        row["landedIds"] = json!(landed);
        row["landedCorrectly"] =
            json!(correct && landed.len() == 1 && target.is_none_or(|id| landed[0] == id));
    }
    if let Some(path) = std::env::var_os("AIMEMORY_029_ARCHIVE_REPORT") {
        fs::write(path, serde_json::to_vec_pretty(&cases).unwrap()).unwrap();
    }
    for case in &cases {
        println!(
            "{} candidate={} model={} landed={} error={}",
            case["id"],
            case["candidateIncluded"],
            case["modelCorrect"],
            case["landedCorrectly"],
            case["error"]
        );
    }
}
