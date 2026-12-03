<script setup lang="ts">
import { displayPath } from '../paths';
import { computed, nextTick, onMounted, ref, watch } from 'vue';
import { ArrowLeft, Check, Clock3, FileText, FolderOpen, GitBranch, History, Link2, RefreshCw, Search, X } from 'lucide-vue-next';
import { changeMemoryFile, fileList, memoryRead, openAttachment } from '../api';
import type { FileChange, FileView, MemorySummary, Repository } from '../types';
import AppSelect from './AppSelect.vue';

const props = defineProps<{
  repositories: Repository[];
  memories: MemorySummary[];
  initialFile: string | null;
  initialVersion: string | null;
}>();
const emit = defineEmits<{ changed: []; 'open-memory': [id: string] }>();
const files = ref<FileView[]>([]);
const repositoryId = ref('');
const query = ref('');
const selectedId = ref(props.initialFile);
const versionId = ref(props.initialVersion);
const memoryId = ref('');
const detailOpen = ref(Boolean(props.initialFile));
const backButton = ref<HTMLButtonElement>();
const searchInput = ref<HTMLInputElement>();
const loading = ref(false);
const busy = ref(false);
const error = ref('');

const visible = computed(() => files.value.filter(file =>
  (!repositoryId.value || file.repositoryId === repositoryId.value)
  && file.name.toLocaleLowerCase().includes(query.value.trim().toLocaleLowerCase())));
const selected = computed(() => visible.value.find(file => file.id === selectedId.value) ?? visible.value[0]);
const version = computed(() => selected.value?.versions.find(version => version.id === versionId.value));
const versions = computed(() => selected.value?.versions.slice().reverse() ?? []);
const repositoryOptions = computed(() => [
  { value: '', label: '全部仓库' },
  ...props.repositories.map(repo => ({ value: repo.id, label: repo.name })),
]);
const memoryOptions = computed(() => [
  { value: '', label: '选择记忆' },
  ...props.memories.map(memory => ({
    value: memory.id,
    label: memory.retentionState === 'forgotten' ? `${memory.title} · 已遗忘` : memory.title,
  })),
]);
const repositoryName = (id: string) => props.repositories.find(repo => repo.id === id)?.name ?? '本地文件';
const dateFormat = new Intl.DateTimeFormat('zh-CN', { year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' });
const numberFormat = new Intl.NumberFormat('zh-CN');
const date = (text: string) => dateFormat.format(new Date(text)).replaceAll('/', '-');

watch(selected, (file, old) => {
  if ((old && file?.id !== old.id) || !file?.versions.some(item => item.id === versionId.value)) {
    versionId.value = file?.latestVersionId ?? null;
  }
  if (file?.id !== old?.id) memoryId.value = '';
});

async function load() {
  loading.value = true;
  error.value = '';
  try { files.value = await fileList(); }
  catch (cause) { error.value = String(cause); }
  finally { loading.value = false; }
}

async function select(file: FileView) {
  selectedId.value = file.id;
  detailOpen.value = true;
  error.value = '';
  await nextTick();
  if (backButton.value?.offsetWidth) backButton.value.focus();
}

async function backToList() {
  detailOpen.value = false;
  await nextTick();
  searchInput.value?.focus();
}

async function openFile(id: string, version: string | null) {
  error.value = '';
  try { await openAttachment(id, version); }
  catch (cause) { error.value = String(cause); }
}

async function change(id: string, input: FileChange) {
  if (busy.value) return;
  busy.value = true;
  error.value = '';
  try {
    const memory = await memoryRead(id);
    await changeMemoryFile(id, memory.revision, input);
    if (input.action === 'link') memoryId.value = '';
    await load();
    emit('changed');
  } catch (cause) {
    error.value = String(cause);
  } finally {
    busy.value = false;
  }
}

onMounted(load);
</script>

<template>
  <section class="files-page" data-testid="file-management">
    <div class="files-workspace" :class="{ 'file-reader-visible': detailOpen && selected }">
      <aside class="files-list glass-surface" aria-label="文件列表">
        <div class="list-head">
          <div class="list-heading-row">
            <h1>文件管理</h1>
            <button type="button" class="icon-button" aria-label="刷新文件列表" title="刷新文件列表" :disabled="loading || busy" @click="load">
              <RefreshCw :size="17" :class="{ spinning: loading }" />
            </button>
          </div>
          <div class="search-field">
            <Search :size="19" aria-hidden="true" />
            <input ref="searchInput" v-model="query" aria-label="搜索文件" placeholder="搜索文件名" />
            <button v-if="query" type="button" class="icon-button" aria-label="清空文件搜索" @click="query = ''">
              <X :size="15" />
            </button>
          </div>
          <div class="file-filter">
            <GitBranch :size="15" aria-hidden="true" />
            <AppSelect v-model="repositoryId" :options="repositoryOptions" aria-label="筛选文件仓库" />
          </div>
          <div class="list-result-label">
            <span>{{ query.trim() || repositoryId ? '筛选结果' : '已归档文件' }}<b>{{ visible.length }}</b></span>
          </div>
        </div>
        <div class="result-scroll" :aria-busy="loading">
          <p v-if="error && !selected" class="search-error file-error" role="alert">{{ error }}</p>
          <button v-for="file in visible" :key="file.id" type="button" class="memory-result file-result" :class="{ selected: selected?.id === file.id }" :aria-current="selected?.id === file.id || undefined" :title="file.name" @click="select(file)">
            <FileText :size="18" aria-hidden="true" />
            <span class="file-result-text">
              <strong>{{ file.name }}</strong>
              <small>{{ repositoryName(file.repositoryId) }} · {{ file.versions.length }} 个版本</small>
            </span>
          </button>
          <div v-if="!visible.length && !error" class="list-empty file-list-empty" role="status">
            {{ loading ? '正在读取文件…' : query.trim() || repositoryId ? '没有符合条件的文件' : '暂无归档文件' }}
          </div>
        </div>
      </aside>

      <section class="file-reader" aria-label="文件详情">
        <header class="reader-toolbar file-toolbar">
          <button ref="backButton" type="button" class="file-back text-button" @click="backToList">
            <ArrowLeft :size="16" aria-hidden="true" />返回文件列表
          </button>
          <span class="file-reader-label reader-label"><FileText :size="16" aria-hidden="true" />文件详情</span>
          <div v-if="selected" class="reader-actions">
            <button type="button" class="text-button" @click="openFile(selected.id, null)"><FolderOpen :size="16" aria-hidden="true" />打开原文件</button>
          </div>
        </header>
        <div v-if="selected" :key="selected.id" class="reader-scroll file-reader-scroll">
          <article class="reader-content">
            <p v-if="error" class="search-error file-error" role="alert">{{ error }}</p>
            <header class="memory-heading file-heading">
              <h1>{{ selected.name }}</h1>
              <div class="memory-meta">
                <span><GitBranch :size="15" aria-hidden="true" />{{ repositoryName(selected.repositoryId) }}</span>
                <span v-if="selected.lastCapturedAt"><Clock3 :size="15" aria-hidden="true" />最近备份 {{ date(selected.lastCapturedAt) }}</span>
              </div>
              <div class="file-origin">
                <span>原始路径</span>
                <p>{{ displayPath(selected.originalPath) }}</p>
              </div>
            </header>

            <section class="file-section" aria-labelledby="file-versions-heading">
              <div class="file-section-heading">
                <h2 id="file-versions-heading"><History :size="17" aria-hidden="true" />备份版本 <span class="file-count">{{ versions.length }}</span></h2>
                <button type="button" class="button primary" :disabled="!version" @click="openFile(selected.id, versionId)"><FolderOpen :size="15" aria-hidden="true" />打开备份</button>
              </div>
              <ul v-if="versions.length" class="file-versions">
                <li v-for="item in versions" :key="item.id">
                  <button type="button" class="file-version" :aria-pressed="versionId === item.id" @click="versionId = item.id">
                    <span class="file-version-content">
                      <span class="file-version-time"><time :datetime="item.capturedAt">{{ date(item.capturedAt) }}</time><span v-if="item.id === selected.latestVersionId" class="file-latest">最新</span></span>
                      <small>{{ numberFormat.format(item.size) }} 字节 · {{ item.id.slice(0, 8) }}</small>
                    </span>
                    <Check v-if="versionId === item.id" :size="17" aria-hidden="true" />
                  </button>
                </li>
              </ul>
              <p v-else class="file-section-empty muted">暂无可用备份</p>
            </section>

            <section class="file-section" aria-labelledby="file-memories-heading">
              <div class="file-section-heading">
                <h2 id="file-memories-heading"><Link2 :size="17" aria-hidden="true" />关联记忆 <span class="file-count">{{ selected.memories.length }}</span></h2>
              </div>
              <div v-if="version" class="file-link-picker">
                <AppSelect v-model="memoryId" :options="memoryOptions" :disabled="busy" aria-label="要关联的记忆" />
                <button type="button" class="button" :disabled="!memoryId || busy" @click="change(memoryId, { action: 'link', fileId: selected.id, versionId: version.id })">关联此版本</button>
              </div>
              <ul v-if="selected.memories.length" class="file-memories">
                <li v-for="memory in selected.memories" :key="memory.id">
                  <div class="file-memory-title">
                    <button type="button" class="text-button" @click="emit('open-memory', memory.id)">{{ memory.title }}</button>
                    <span v-if="memory.forgotten" class="kind-chip">已遗忘</span>
                  </div>
                  <p v-if="memory.unreadable" class="muted" role="status">{{ memory.unreadable }}</p>
                  <div class="file-memory-actions">
                    <button v-if="memory.versionId" type="button" class="text-button" @click="openFile(selected.id, memory.versionId)">打开关联版本</button>
                    <button v-if="memory.unreadable" type="button" class="text-button" :disabled="busy" @click="change(memory.id, { action: 'retry', fileId: selected.id, sourceId: memory.sourceId })">重试备份</button>
                    <button type="button" class="text-button" :disabled="busy" @click="change(memory.id, { action: 'unlink', fileId: selected.id })">解除关联</button>
                  </div>
                </li>
              </ul>
              <p v-else class="file-section-empty muted">暂无关联记忆</p>
            </section>
          </article>
        </div>
        <div v-else class="reader-empty">
          <span class="welcome-mark"><FileText :size="28" aria-hidden="true" /></span>
          <h1>文件详情</h1>
          <p>选择文件后可查看备份和关联记忆。</p>
        </div>
      </section>
    </div>
  </section>
</template>

<style scoped>
.files-page { flex: 1; display: flex; min-width: 0; min-height: 0; container-type: inline-size; }
.files-workspace {
  flex: 1;
  min-width: 0;
  display: grid;
  grid-template: minmax(0, 1fr) / clamp(278px, 32%, 380px) minmax(0, 1fr);
  gap: var(--shell-gap);
}
.files-list, .file-reader {
  display: flex;
  flex-direction: column;
  min-width: 0;
  min-height: 0;
  border-radius: var(--radius-shell);
  overflow: hidden;
}
.files-list .search-field { margin-top: 18px; }
.file-filter { display: flex; align-items: center; gap: 8px; margin-top: 12px; color: var(--muted); }
.file-filter :deep(.app-select) { min-width: 108px; }
.files-list .list-result-label { margin-block: 22px 12px; }
.file-result { display: flex; align-items: center; gap: 12px; padding-block: 13px; }
.file-result::before { top: 16px; bottom: 16px; }
.file-result > svg { color: var(--muted); }
.file-result.selected > svg, .file-result.selected strong { color: var(--accent-text); }
.file-result-text { min-width: 0; }
.file-result strong, .file-result small { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.file-result strong { font-size: var(--font-size-body); font-weight: 600; }
.file-result small { margin-top: 5px; color: var(--muted); font-size: var(--font-size-label); }
.file-list-empty { font-size: var(--font-size-body); color: var(--muted); }

.file-reader { border: 1px solid var(--glass-edge); background: var(--bg); box-shadow: var(--glass-shadow); }
.file-toolbar, .file-reader-scroll { padding-inline: clamp(20px, 4cqi, 40px); }
.file-reader-scroll { min-height: 0; }
.file-toolbar .file-reader-label { display: flex; }
.file-back { display: none; }
.file-heading > h1 { margin-top: 0; }
.file-origin { margin-top: 20px; padding: 12px 14px; background: var(--surface); border-radius: var(--radius-control); color: var(--muted); font-size: var(--font-size-label); line-height: 1.6; }
.file-origin p { margin-top: 4px; color: var(--fg); overflow-wrap: anywhere; }
.file-section + .file-section { margin-top: 28px; }
.file-section-heading, .file-section-heading h2, .file-version-time, .file-memory-title { display: flex; align-items: center; gap: 8px; }
.file-section-heading { justify-content: space-between; min-height: 38px; margin-bottom: 10px; }
.file-section-heading h2 { font-size: 16px; font-weight: 600; }
.file-section-heading h2 > svg { flex-shrink: 0; color: var(--muted); }
.file-count { font-size: var(--font-size-label); font-weight: 500; color: var(--muted); }
.file-versions, .file-memories { list-style: none; padding: 0; margin: 0; }
.file-versions { display: grid; gap: 6px; }
.file-version {
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  width: 100%;
  padding: 9px 12px;
  border: 1px solid var(--line);
  border-radius: var(--radius-control);
  background: var(--bg);
  text-align: left;
}
.file-version:hover { border-color: var(--accent-line); }
.file-version[aria-pressed="true"] { background: var(--soft); border-color: var(--accent-line); color: var(--accent-text); }
.file-version-time { flex-wrap: wrap; font-size: 13px; font-weight: 550; }
.file-version small { display: block; margin-top: 3px; color: var(--muted); font-size: var(--font-size-label); }
.file-latest { color: var(--muted); font-size: var(--font-size-label); font-weight: 400; }

.file-link-picker, .file-memory-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 8px; }
.file-link-picker { max-width: 420px; margin-bottom: 10px; }
.file-link-picker :deep(.app-select) { flex: 1 1 160px; min-height: 38px; }
.file-memories li { padding: 9px 0; border-top: 1px solid var(--line); }
.file-memory-title .text-button { padding-inline: 0; text-align: left; color: var(--accent-text); font-weight: 550; overflow-wrap: anywhere; }
.file-memory-actions { gap: 4px; }
.file-memory-actions .text-button { font-size: var(--font-size-label); }
.file-memories li > p, .file-section-empty { font-size: var(--font-size-label); line-height: 1.7; overflow-wrap: anywhere; }
.file-error { margin-inline: 0; overflow-wrap: anywhere; }

@container (max-width: 685px) {
  .files-workspace { grid-template-columns: minmax(0, 1fr); }
  .file-reader, .file-reader-visible .files-list, .file-toolbar .file-reader-label { display: none; }
  .file-reader-visible .file-reader { display: flex; }
  .file-back { display: flex; padding-inline: 0; color: var(--accent-text); }
}
@container (max-width: 420px) {
  .file-toolbar, .file-reader-scroll { padding-inline: 14px; }
  .file-section-heading { flex-wrap: wrap; }
}
</style>
