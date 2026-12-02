use super::*;
use crate::storage::files::{self, FileManifest};
use std::io::{self, Read};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

const MANIFEST_NAME: &str = "manifest.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct BundleManifest {
    #[serde(rename = "type")]
    package_type: String,
    version: u32,
    memories: Vec<MemoryEntry>,
    links: Vec<PortableLink>,
    repositories: Vec<PortableRepository>,
    files: Vec<FileManifest>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MemoryEntry {
    id: String,
    repository: String,
}

pub(super) struct StagedFiles {
    staging: tempfile::TempDir,
    manifests: Vec<FileManifest>,
}

fn memory_entry(index: usize) -> String {
    format!("memories/{index}.md")
}

fn version_entry(file_id: &str, version_id: &str) -> String {
    format!("files/{file_id}/{version_id}.bin")
}

impl Vault {
    pub fn export_zip(&self, path: &Path) -> Result<String, String> {
        let packet = self.memory_package()?;
        let manifest = BundleManifest {
            package_type: packet.package_type,
            version: 2,
            memories: packet
                .memories
                .iter()
                .map(|memory| MemoryEntry {
                    id: memory.id.clone(),
                    repository: memory.repository.clone(),
                })
                .collect(),
            links: packet.links,
            repositories: packet.repositories,
            files: self.manifests()?,
        };
        let directory = path
            .parent()
            .filter(|dir| !dir.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut temporary =
            tempfile::NamedTempFile::new_in(directory).map_err(|e| e.to_string())?;
        let mut zip = ZipWriter::new(temporary.as_file_mut());
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        zip.start_file(MANIFEST_NAME, options)
            .map_err(|e| e.to_string())?;
        serde_json::to_writer_pretty(&mut zip, &manifest).map_err(|e| e.to_string())?;
        for (index, memory) in packet.memories.into_iter().enumerate() {
            zip.start_file(memory_entry(index), options)
                .map_err(|e| e.to_string())?;
            zip.write_all(memory.markdown.as_bytes())
                .map_err(|e| e.to_string())?;
        }
        for file in &manifest.files {
            for version in &file.versions {
                zip.start_file(
                    version_entry(&file.id, &version.id),
                    options.large_file(version.size >= u32::MAX as u64),
                )
                .map_err(|e| e.to_string())?;
                let path = self.snapshot_path(file, &version.id);
                let mut source = fs::File::open(&path)
                    .map_err(|e| format!("无法导出备份 {}：{e}", file.name))?;
                io::copy(&mut source, &mut zip).map_err(|e| e.to_string())?;
            }
        }
        zip.finish().map_err(|e| e.to_string())?;
        temporary.as_file().sync_all().map_err(|e| e.to_string())?;
        temporary.persist(path).map_err(|e| e.to_string())?;
        Ok(path.display().to_string())
    }

    pub fn prepare_zip(
        &self,
        path: &Path,
        preview: &mut ImportPreview,
    ) -> Result<PreparedMemoryImport, String> {
        let file = fs::File::open(path).map_err(|e| e.to_string())?;
        let mut zip = ZipArchive::new(file).map_err(|e| format!("无法读取记忆 ZIP 包：{e}"))?;
        let manifest: BundleManifest =
            serde_json::from_reader(zip.by_name(MANIFEST_NAME).map_err(|e| e.to_string())?)
                .map_err(|e| format!("记忆包清单格式错误：{e}"))?;
        if manifest.package_type != "aimemory.memories" || manifest.version != 2 {
            return Err("不支持该记忆 ZIP 包的类型或版本".into());
        }

        let mut expected = BTreeSet::from([MANIFEST_NAME.to_string()]);
        expected.extend((0..manifest.memories.len()).map(memory_entry));
        let mut manifests = BTreeMap::new();
        for file in &manifest.files {
            files::validate_manifest(file).map_err(|e| e.to_string())?;
            if manifests.insert(&file.id, file).is_some() {
                return Err("记忆包包含重复文件清单".into());
            }
            expected.extend(
                file.versions
                    .iter()
                    .map(|version| version_entry(&file.id, &version.id)),
            );
        }
        for index in 0..zip.len() {
            let entry = zip.by_index(index).map_err(|e| e.to_string())?;
            let name = entry.name().map_err(|e| e.to_string())?;
            if !entry.is_file() || entry.is_symlink() || !expected.remove(name.as_ref()) {
                return Err(format!("记忆包包含意外条目：{name}"));
            }
        }
        if !expected.is_empty() {
            return Err("记忆包缺少清单中的文件".into());
        }

        let mut memories = Vec::new();
        for (index, entry) in manifest.memories.into_iter().enumerate() {
            let mut markdown = String::new();
            zip.by_name(&memory_entry(index))
                .map_err(|e| e.to_string())?
                .read_to_string(&mut markdown)
                .map_err(|e| e.to_string())?;
            memories.push(PortableMemory {
                id: entry.id,
                repository: entry.repository,
                markdown,
            });
        }
        let packet = MemoryPackage {
            package_type: manifest.package_type,
            version: 2,
            memories,
            links: manifest.links,
            repositories: manifest.repositories,
        };
        let mut plan = self.prepare_memory_import(packet, preview)?;
        for memory in &plan.entries {
            let mut links = BTreeSet::new();
            let mut current = BTreeSet::new();
            for link in files::links(&memory.document.meta)? {
                let available = manifests.get(&link.file_id);
                if (link.current && !current.insert(link.file_id.clone()))
                    || !links.insert((link.file_id.clone(), link.source_id))
                    || available.is_none()
                    || link.version_id.as_ref().is_some_and(|id| {
                        !available
                            .unwrap()
                            .versions
                            .iter()
                            .any(|version| &version.id == id)
                    })
                {
                    return Err(format!("记忆 {} 的文件关联与清单不符", memory.id));
                }
            }
        }

        let staging = tempfile::tempdir().map_err(|e| e.to_string())?;
        for file in &manifest.files {
            for version in &file.versions {
                let name = version_entry(&file.id, &version.id);
                let path = staging.path().join(&name);
                fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                let mut target = fs::File::create(&path).map_err(|e| e.to_string())?;
                let input = zip.by_name(&name).map_err(|e| e.to_string())?;
                if input.size() != version.size {
                    return Err(format!("备份大小不符：{}", file.name));
                }
                let mut reader = input.take(version.size.saturating_add(1));
                let mut hasher = blake3::Hasher::new();
                let mut bytes = [0; 64 * 1024];
                let mut total = 0;
                loop {
                    let count = reader.read(&mut bytes).map_err(|e| e.to_string())?;
                    if count == 0 {
                        break;
                    }
                    hasher.update(&bytes[..count]);
                    target
                        .write_all(&bytes[..count])
                        .map_err(|e| e.to_string())?;
                    total += count as u64;
                }
                if total != version.size || hasher.finalize().to_hex().as_str() != version.id {
                    return Err(format!("备份校验未通过：{}", file.name));
                }
            }
        }
        preview.file_count = manifest.files.len();
        preview.file_version_count = manifest.files.iter().map(|file| file.versions.len()).sum();
        plan.staged_files = Some(StagedFiles {
            staging,
            manifests: manifest.files,
        });
        Ok(plan)
    }
}

impl StagedFiles {
    pub(super) fn install(&self, vault: &Vault) -> Result<(), String> {
        for incoming in &self.manifests {
            let path = vault.files_root().join(&incoming.id).join("manifest.json");
            let mut local = match files::read_manifest(&path) {
                Ok(local) => local,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    let mut local = incoming.clone();
                    local.versions.clear();
                    local
                }
                Err(error) => return Err(error.to_string()),
            };
            for version in &incoming.versions {
                let destination = vault.snapshot_path(&local, &version.id);
                if !destination.is_file() {
                    let parent = destination.parent().unwrap();
                    fs::create_dir_all(parent).map_err(|e| e.to_string())?;
                    let mut temporary =
                        tempfile::NamedTempFile::new_in(parent).map_err(|e| e.to_string())?;
                    let path = self
                        .staging
                        .path()
                        .join(version_entry(&incoming.id, &version.id));
                    let mut source = fs::File::open(path).map_err(|e| e.to_string())?;
                    io::copy(&mut source, &mut temporary).map_err(|e| e.to_string())?;
                    temporary.as_file().sync_all().map_err(|e| e.to_string())?;
                    temporary.persist(&destination).map_err(|e| e.to_string())?;
                }
                if !local.versions.iter().any(|own| own.id == version.id) {
                    local.versions.push(version.clone());
                }
            }
            if incoming.last_captured_at > local.last_captured_at {
                local.last_captured_at = incoming.last_captured_at.clone();
                local.latest_version_id = incoming.latest_version_id.clone();
            }
            write_atomic(
                &path,
                &serde_json::to_vec_pretty(&local).map_err(|e| e.to_string())?,
            )?;
        }
        Ok(())
    }
}
