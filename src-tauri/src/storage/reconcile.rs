use super::*;

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ReconcileSelection {
    pub previous_id: String,
    pub current_id: String,
    pub previous_revision: String,
    pub current_revision: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconcileCandidate {
    #[serde(flatten)]
    pub selection: ReconcileSelection,
    pub previous_title: String,
    pub current_title: String,
    pub previous_conclusion: String,
    pub current_conclusion: String,
    pub previous_evidence: Vec<EvidenceSource>,
    pub current_evidence: Vec<EvidenceSource>,
    pub previous_as_of: Option<String>,
    pub current_as_of: Option<String>,
    pub can_forget: bool,
}

impl Vault {
    pub fn preview_reconciliation(
        &self,
        repository: Option<&str>,
    ) -> Result<Vec<ReconcileCandidate>, String> {
        let records = self.search_in(repository, "", Some(MemoryScope::Current))?;
        let mut groups = BTreeMap::<(&str, &str), Vec<&MemorySummary>>::new();
        let mut by_id = BTreeMap::new();
        let mut by_title_phrase = BTreeMap::<(&str, String), Vec<&MemorySummary>>::new();
        for record in &records {
            by_id.insert(record.id.as_str(), record);
            for phrase in title_phrases(&record.title) {
                by_title_phrase
                    .entry((&record.repository_id, phrase))
                    .or_default()
                    .push(record);
            }
            groups
                .entry((&record.repository_id, record.title.trim()))
                .or_default()
                .push(record);
        }
        let mut pairs = BTreeSet::new();
        let order = |previous: &MemorySummary, current: &MemorySummary| {
            previous
                .state
                .conclusion_as_of
                .as_ref()
                .zip(current.state.conclusion_as_of.as_ref())
                .map_or_else(
                    || previous.updated_at.cmp(&current.updated_at),
                    |(a, b)| a.cmp(b),
                )
                .then_with(|| previous.id.cmp(&current.id))
        };
        for candidates in groups.values_mut().filter(|group| group.len() > 1) {
            candidates.sort_by(|a, b| order(a, b));
            let Some((current, previous)) = candidates.split_last() else {
                continue;
            };
            for old in previous {
                pairs.insert((old.id.clone(), current.id.clone()));
            }
        }
        let mut related = BTreeSet::new();
        for candidates in by_title_phrase.values_mut().filter(|group| group.len() > 1) {
            candidates.sort_by(|a, b| order(a, b));
            if let Some((current, previous)) = candidates.split_last() {
                related.extend(
                    previous
                        .iter()
                        .map(|older| (older.id.as_str(), current.id.as_str())),
                );
            }
        }
        let mut statement = self.db.prepare(
            "SELECT repository_id, p.path, m.id FROM memory_code_paths p JOIN memories m ON m.id=p.memory_id
             WHERE (?1 IS NULL OR repository_id=?1)
             UNION ALL
             SELECT repository_id, s.source_id, m.id FROM memory_sources s JOIN memories m ON m.id=s.memory_id
             WHERE (?1 IS NULL OR repository_id=?1)"
        ).map_err(|e| e.to_string())?;
        let indexed = statement
            .query_map([repository], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                ))
            })
            .map_err(|e| e.to_string())?;
        let mut shared = BTreeMap::<(String, String), Vec<&MemorySummary>>::new();
        for row in indexed {
            let (repository, source, id) = row.map_err(|e| e.to_string())?;
            if let Some(record) = by_id.get(id.as_str()) {
                shared.entry((repository, source)).or_default().push(record);
            }
        }
        for candidates in shared.values_mut().filter(|group| group.len() > 1) {
            candidates.sort_by(|a, b| order(a, b));
            if let Some((current, previous)) = candidates.split_last() {
                related.extend(
                    previous
                        .iter()
                        .map(|older| (older.id.as_str(), current.id.as_str())),
                );
            }
        }
        let graph = self.complete_memory_graph()?;
        for edge in &graph.edges {
            let Some((a, b)) = by_id
                .get(edge.source.as_str())
                .zip(by_id.get(edge.target.as_str()))
            else {
                continue;
            };
            if a.repository_id != b.repository_id {
                continue;
            }
            let (previous, current) = if order(a, b).is_lt() { (a, b) } else { (b, a) };
            related.insert((&previous.id, &current.id));
        }
        for (previous, current) in related {
            if previous == current {
                continue;
            }
            let (previous, current) = (by_id[previous], by_id[current]);
            let query = KeywordQuery::new(&previous.title);
            let text = format!("{} {}", current.title, current.summary).to_lowercase();
            if query.version_matches(&text)
                && (query.exact_basis(&text).is_some()
                    || query.score(&current.title.to_lowercase(), &text) >= 7)
            {
                pairs.insert((previous.id.clone(), current.id.clone()));
            }
        }
        let mut candidates = Vec::new();
        for (previous, current) in pairs {
            let previous = self.read(&previous)?;
            let current = self.read(&current)?;
            let can_forget = self.coverage(&previous, &current).is_some();
            candidates.push(ReconcileCandidate {
                selection: ReconcileSelection {
                    previous_id: previous.summary.id,
                    current_id: current.summary.id,
                    previous_revision: previous.revision,
                    current_revision: current.revision,
                },
                previous_title: previous.summary.title,
                current_title: current.summary.title,
                previous_conclusion: previous.current_conclusion,
                current_conclusion: current.current_conclusion,
                previous_evidence: previous.evidence_sources,
                current_evidence: current.evidence_sources,
                previous_as_of: previous.summary.state.conclusion_as_of,
                current_as_of: current.summary.state.conclusion_as_of,
                can_forget,
            });
        }
        Ok(candidates)
    }

    pub fn apply_reconciliation(
        &mut self,
        selections: &[ReconcileSelection],
    ) -> Result<usize, String> {
        let mut seen = BTreeSet::new();
        for selection in selections {
            if !seen.insert(selection.previous_id.as_str()) {
                return Err("同一条记忆只能选择一个承接事项".into());
            }
            if selections
                .iter()
                .any(|other| other.previous_id == selection.current_id)
            {
                return Err("请将同组旧记忆直接关联到最终承接事项".into());
            }
            let previous = self.read(&selection.previous_id)?;
            let current = self.read(&selection.current_id)?;
            if !same_active_topic_scope(&previous, &current)
                || previous.revision != selection.previous_revision
                || current.revision != selection.current_revision
            {
                return Err("候选已变化，请重新预览后应用".into());
            }
        }
        let now = Utc::now().to_rfc3339();
        for selection in selections {
            let previous = self.read(&selection.previous_id)?;
            let current = self.read(&selection.current_id)?;
            self.reconcile_records(previous, current, &now, false)?;
        }
        Ok(selections.len())
    }

    pub fn reconcile_archive(
        &mut self,
        previous_id: &str,
        current_id: &str,
        time: &str,
    ) -> Result<(), String> {
        if !self
            .db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM memories WHERE id=?1)",
                [previous_id],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|e| e.to_string())?
        {
            return Ok(());
        }
        let previous = self.read(previous_id)?;
        let current = self.read(current_id)?;
        if same_active_topic_scope(&previous, &current)
            && previous
                .summary
                .state
                .conclusion_as_of
                .as_ref()
                .is_none_or(|as_of| time >= as_of.as_str())
        {
            self.reconcile_records(previous, current, time, true)?;
        }
        Ok(())
    }

    fn reconcile_records(
        &mut self,
        previous: MemoryRecord,
        current: MemoryRecord,
        time: &str,
        automated: bool,
    ) -> Result<(), String> {
        let coverage = self.coverage(&previous, &current);
        if automated && coverage.is_none() {
            return Ok(());
        }
        if let Some(coverage) = coverage {
            self.preserve_replaced_sources(&previous, &current, coverage)?;
        }
        let path = Path::new(&previous.summary.path);
        let mut document = parse_document(path)?;
        let forget = automated;
        set(
            &mut document.meta,
            "conclusion_state",
            &ConclusionState::Superseded,
        )?;
        set(&mut document.meta, "conclusion_as_of", &time)?;
        set(&mut document.meta, "superseded_by", &current.summary.id)?;
        if forget {
            set(
                &mut document.meta,
                "retention_state",
                &RetentionState::Forgotten,
            )?;
            set(&mut document.meta, "retention_owner", &Owner::Auto)?;
            set(
                &mut document.meta,
                "retention_reason",
                &"承接事项已保存全部内容、来源和关联版本",
            )?;
            set(&mut document.meta, "retention_changed_at", &time)?;
        }
        set(&mut document.meta, "updated_at", &Utc::now().to_rfc3339())?;
        self.persist_document(
            &previous.summary.id,
            path,
            &document.meta,
            &document.markdown,
            Some(&previous.revision),
            if forget {
                "承接完成 · 自动遗忘"
            } else {
                "人工整理 · 标为已被替代"
            },
        )?;
        Ok(())
    }

    fn coverage(&self, previous: &MemoryRecord, current: &MemoryRecord) -> Option<Coverage> {
        let coverage = covered(previous, current)?;
        for link in &previous.file_links {
            self.file_path(&link.file_id, Some(link.version_id.as_deref()?))
                .ok()?;
        }
        Some(coverage)
    }

    fn preserve_replaced_sources(
        &mut self,
        previous: &MemoryRecord,
        current: &MemoryRecord,
        coverage: Coverage,
    ) -> Result<(), String> {
        let current_path = Path::new(&current.summary.path);
        let mut current_doc = parse_document(current_path)?;
        let previous_doc = parse_document(Path::new(&previous.summary.path))?;
        let sources = archive_sources(&previous_doc.meta)?;
        let mut followups: Vec<ArchiveSource> = meta_map(&current_doc.meta, "codex_followups")?;
        let mut markdown = current_doc.markdown.clone();
        for (id, quote) in coverage.sources {
            let source = sources
                .iter()
                .find(|source| source.source_id == id)
                .ok_or("承接时找不到旧记忆的来源")?;
            markdown = memory_markdown::append_section(
                &markdown,
                "原文依据",
                &source_evidence(source, &quote),
            );
            followups.push(source.clone());
        }
        let mut links = current.file_links.clone();
        for mut link in coverage.attachments {
            if links
                .iter()
                .any(|existing| existing.file_id == link.file_id && existing.current)
            {
                link.current = false;
            }
            links.push(link);
        }
        let mut related = current.outgoing_related_ids.clone();
        for target in &previous.outgoing_related_ids {
            if target != &current.summary.id && !related.contains(target) {
                related.push(target.clone());
            }
        }
        set(&mut current_doc.meta, "codex_followups", &followups)?;
        set(&mut current_doc.meta, "file_links", &links)?;
        set(&mut current_doc.meta, "related_ids", &related)?;
        set(
            &mut current_doc.meta,
            "updated_at",
            &Utc::now().to_rfc3339(),
        )?;
        self.persist_document(
            &current.summary.id,
            current_path,
            &current_doc.meta,
            &markdown,
            Some(&current.revision),
            &format!("承接旧记忆 · {}", previous.summary.id),
        )?;
        Ok(())
    }
}

fn title_phrases(title: &str) -> BTreeSet<String> {
    title
        .chars()
        .collect::<Vec<_>>()
        .windows(4)
        .filter(|chars| {
            chars
                .iter()
                .all(|character| ('\u{4e00}'..='\u{9fff}').contains(character))
        })
        .map(|chars| chars.iter().collect())
        .collect()
}

fn same_active_topic_scope(previous: &MemoryRecord, current: &MemoryRecord) -> bool {
    previous.summary.id != current.summary.id
        && previous.summary.repository_id == current.summary.repository_id
        && !previous.summary.state.forgotten()
        && previous.summary.state.current()
        && !current.summary.state.forgotten()
        && current.summary.state.current()
}

struct Coverage {
    sources: Vec<(String, String)>,
    attachments: Vec<AttachmentLink>,
}

fn covered(previous: &MemoryRecord, current: &MemoryRecord) -> Option<Coverage> {
    let state = &previous.summary.state;
    let sections = memory_markdown::section_ranges(&previous.markdown);
    let prefix = sections.first().map_or(previous.markdown.as_str(), |s| {
        &previous.markdown[..s.start]
    });
    if state.priority_owner == Owner::Manual
        || state.priority == Priority::Core
        || state.retention_owner == Owner::Manual
        || previous.conclusion_owner != "auto"
        || previous.evidence_sources.is_empty()
        || !previous.suggestions.is_empty()
        || !current
            .markdown
            .contains(previous.current_conclusion.trim())
        || !current.markdown.contains(prefix.trim())
        || sections.into_iter().any(|section| {
            !matches!(section.info.title.as_str(), "更新日志" | "原文依据")
                && !current
                    .markdown
                    .contains(previous.markdown[section.body_start..section.end].trim())
        })
    {
        return None;
    }
    let mut sources = Vec::new();
    for source in &previous.evidence_sources {
        let quote = source.quote.as_ref()?;
        if let Some(existing) = current
            .evidence_sources
            .iter()
            .find(|existing| existing.source_id == source.source_id)
        {
            if existing.quote.as_ref() != Some(quote) {
                return None;
            }
        } else {
            sources.push((source.source_id.clone(), quote.clone()));
        }
    }
    let mut attachments = Vec::new();
    for link in &previous.file_links {
        if link.version_id.is_none() || link.error.is_some() {
            return None;
        }
        if let Some(existing) = current.file_links.iter().find(|existing| {
            existing.file_id == link.file_id && existing.source_id == link.source_id
        }) {
            if existing.version_id != link.version_id || existing.error.is_some() {
                return None;
            }
        } else {
            attachments.push(link.clone());
        }
    }
    Some(Coverage {
        sources,
        attachments,
    })
}
