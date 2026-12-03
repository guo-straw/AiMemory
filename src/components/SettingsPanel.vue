<script setup lang="ts">
import { displayPath } from '../paths';
import { computed, reactive, ref, watch } from 'vue';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import {
  Archive, Check, Clock3, Folder, FolderOpen, FolderPlus,
  GitBranch, Pencil, Plus, RefreshCw, Trash2,
} from 'lucide-vue-next';
import { chooseCodexDirectory, chooseHarnessDirectory, chooseProjectDirectory } from '../api';
import { createServiceDraft, serviceInput } from '../model-services';
import type {
  AppSettings, ArchiveStatus, ChatBackend, ClientSource, FolderRoot,
  Repository, RepositoryMode, ServiceProvider, SettingsInput, Workspace,
} from '../types';
import AppUpdate from './AppUpdate.vue';
import ApiKeyGuideDrawer from './ApiKeyGuideDrawer.vue';
import ModelService from './ModelService.vue';
import McpConnection from './McpConnection.vue';
import GeneralSettings from './GeneralSettings.vue';

const props = defineProps<{
  settings: AppSettings | null;
  workspace: Workspace;
  saving: boolean;
  loading: boolean;
  archive?: ArchiveStatus | null;
  loadError?: string;
  refreshError?: string;
  transferring?: boolean;
}>();

const emit = defineEmits<{
  save: [input: SettingsInput, tab: 'models' | 'archive' | 'library'];
  chooseWorkspace: [];
  openWorkspace: [];
  refresh: [];
  addRepository: [];
  repositoryMenu: [event: MouseEvent, repository: Repository];
  openArchive: [];
}>();

const tab = ref('models');
const fileCheckError = ref('');
const folderError = ref('');
const guideProvider = ref<ServiceProvider | null>(null);
const tabs = [
  { key: 'general', label: '通用' },
  { key: 'models', label: '模型服务' },
  { key: 'library', label: '记忆库与仓库' },
  { key: 'archive', label: '自动归档' },
  { key: 'mcp', label: 'MCP 接入' },
  { key: 'theme', label: '主题与外观' },
  { key: 'transfer', label: '导入与导出' },
  { key: 'update', label: '应用更新' },
];

const draft = reactive({
  chat: createServiceDraft('chat'),
  embedding: createServiceDraft('embedding'),
  codexDirectory: '',
  harnessDirectory: '',
  archiveSources: ['codex'] as ClientSource[],
  archiveEnabled: false,
  runInBackground: false,
  chatBackend: 'api' as ChatBackend,
  codexCliPath: '',
  codexCliModel: '',
  repositoryMode: 'git' as RepositoryMode,
  repositoryRoots: [] as FolderRoot[],
});

function chooseTab(key: string) {
  tab.value = key;
}

const directoryError = ref('');
const initial = ref('');
const dirty = computed(() => initial.value !== '' && JSON.stringify(draft) !== initial.value);
const showSave = computed(() => ['models', 'archive'].includes(tab.value) || dirty.value);

function reset() {
  const settings = props.settings;
  if (!settings) return;
  draft.chat = createServiceDraft('chat', settings.chat);
  draft.embedding = createServiceDraft('embedding', settings.embedding);
  draft.codexDirectory = settings.codexDirectory;
  draft.harnessDirectory = settings.harnessDirectory ?? '';
  draft.archiveSources = [...(settings.archiveSources ?? ['codex'])];
  draft.archiveEnabled = settings.archiveEnabled;
  draft.runInBackground = settings.runInBackground;
  draft.chatBackend = settings.chatBackend ?? 'api';
  draft.codexCliPath = settings.codexCliPath ?? '';
  draft.codexCliModel = settings.codexCliModel ?? '';
  draft.repositoryMode = settings.repositoryMode ?? 'git';
  draft.repositoryRoots = (settings.repositoryRoots ?? []).map(item => ({ id: item.id, path: item.path }));
  folderError.value = '';
  initial.value = JSON.stringify(draft);
}

watch(() => props.settings, reset, { immediate: true });

function submit() {
  if (props.saving || props.loading || props.transferring || !props.settings) return;
  emit('save', {
    chat: serviceInput(draft.chat, props.settings.chat),
    embedding: serviceInput(draft.embedding, props.settings.embedding),
    codexDirectory: draft.codexDirectory,
    harnessDirectory: draft.harnessDirectory,
    archiveSources: [...draft.archiveSources],
    archiveEnabled: draft.archiveEnabled,
    runInBackground: draft.runInBackground,
    chatBackend: draft.chatBackend,
    codexCliPath: draft.codexCliPath,
    codexCliModel: draft.codexCliModel,
    repositoryMode: draft.repositoryMode,
    repositoryRoots: draft.repositoryRoots.map(item => ({ id: item.id, path: item.path })),
  }, tab.value === 'archive' ? 'archive' : tab.value === 'library' ? 'library' : 'models');
}

function folderName(path: string) {
  const normalized = displayPath(path).replace(/[\\/]+$/, '');
  return normalized.split(/[\\/]/).pop() || normalized || '未命名文件夹';
}

async function addFolderRoot() {
  folderError.value = '';
  try {
    const selected = await chooseProjectDirectory();
    if (!selected) return;
    if (draft.repositoryRoots.some(item => item.path === selected)) {
      folderError.value = '该目录已在项目文件夹列表中';
      return;
    }
    draft.repositoryRoots.push({ id: '', path: selected });
  } catch (error) {
    folderError.value = String(error);
  }
}

async function editFolderRoot(index: number) {
  folderError.value = '';
  try {
    const selected = await chooseProjectDirectory();
    if (!selected) return;
    if (draft.repositoryRoots.some((item, i) => i !== index && item.path === selected)) {
      folderError.value = '该目录已在项目文件夹列表中';
      return;
    }
    draft.repositoryRoots[index] = {
      id: draft.repositoryRoots[index].id,
      path: selected,
    };
  } catch (error) {
    folderError.value = String(error);
  }
}

function removeFolderRoot(index: number) {
  folderError.value = '';
  draft.repositoryRoots.splice(index, 1);
}

async function pickCodexDirectory() {
  directoryError.value = '';
  try {
    const directory = await chooseCodexDirectory();
    if (directory) draft.codexDirectory = directory;
  } catch (error) {
    directoryError.value = String(error);
  }
}

async function pickHarnessDirectory() {
  directoryError.value = '';
  try {
    const directory = await chooseHarnessDirectory();
    if (directory) draft.harnessDirectory = directory;
  } catch (error) {
    directoryError.value = String(error);
  }
}

async function showWorkspaceDirectory() {
  fileCheckError.value = '';
  try {
    await revealItemInDir(props.workspace.root);
  } catch (error) {
    fileCheckError.value = String(error);
  }
}

function dateTime(value: string) {
  return new Date(value).toLocaleString('zh-CN', { hour12: false });
}

defineExpose({ dirty, submit, reset, chooseTab });
</script>

<template>
  <section class="settings-page integration-settings" data-testid="api-settings">
    <div class="page-heading">
      <div>
        <h1>设置与接入</h1>
      </div>
      <div class="settings-save">
        <span v-if="dirty" class="draft-state">有未保存的更改</span>
        <button
          type="button"
          class="button primary"
          :class="{ 'settings-save-placeholder': !showSave }"
          :aria-hidden="!showSave"
          :disabled="!showSave || saving || loading || transferring || !settings"
          data-testid="save-settings"
          @click="submit"
        >
          <Check :size="16" />{{ saving ? '正在保存…' : '保存设置' }}
        </button>
      </div>
    </div>

    <nav class="settings-tabs" aria-label="设置分类">
      <button
        v-for="item in tabs"
        :key="item.key"
        type="button"
        :class="{ active: tab === item.key }"
        :disabled="transferring"
        :aria-current="tab === item.key ? 'page' : undefined"
        :data-testid="`settings-tab-${item.key}`"
        @click="chooseTab(item.key)"
      >{{ item.label }}</button>
    </nav>

    <GeneralSettings v-if="tab === 'general'" :disabled="saving || loading || !!transferring" />

    <div v-if="settings" v-show="tab === 'models'" class="settings-content-grid">
      <ModelService
        v-model="draft.chat"
        v-model:chat-backend="draft.chatBackend"
        v-model:codex-cli-path="draft.codexCliPath"
        v-model:codex-cli-model="draft.codexCliModel"
        kind="chat"
        :saved="settings.chat"
        :disabled="saving || loading"
        @open-guide="guideProvider = $event"
      />
      <ModelService
        v-model="draft.embedding"
        kind="embedding"
        :saved="settings.embedding"
        :disabled="saving || loading"
        @open-guide="guideProvider = $event"
      />
    </div>
    <p v-else-if="tab === 'models' && loadError" class="inline-error" role="alert">{{ loadError }}</p>
    <p v-else-if="tab === 'models'" class="settings-empty">正在读取模型配置…</p>

    <section v-show="tab === 'library'" class="settings-content-grid" data-testid="library-settings">
      <div class="settings-main-panel">
        <section v-if="settings" class="repository-mode-section" aria-labelledby="repo-mode-heading">
          <h2 id="repo-mode-heading" class="section-heading">仓库依据</h2>
          <div class="repository-mode-cards" role="radiogroup" aria-labelledby="repo-mode-heading">
            <button
              type="button"
              role="radio"
              class="mode-card"
              :class="{ selected: draft.repositoryMode === 'git' }"
              :aria-checked="draft.repositoryMode === 'git'"
              :disabled="saving || loading"
              data-testid="repository-mode-git"
              @click="draft.repositoryMode = 'git'"
            >
              <GitBranch :size="20" aria-hidden="true" />
              <div>
                <strong>Git</strong>
                <p>按远程仓库 origin 规范化归组</p>
              </div>
              <span class="mode-radio-dot" aria-hidden="true"><Check v-if="draft.repositoryMode === 'git'" :size="12" /></span>
            </button>
            <button
              type="button"
              role="radio"
              class="mode-card"
              :class="{ selected: draft.repositoryMode === 'folder' }"
              :aria-checked="draft.repositoryMode === 'folder'"
              :disabled="saving || loading"
              data-testid="repository-mode-folder"
              @click="draft.repositoryMode = 'folder'"
            >
              <FolderOpen :size="20" aria-hidden="true" />
              <div>
                <strong>文件夹</strong>
                <p>按配置的根目录与最具体祖先归组</p>
              </div>
              <span class="mode-radio-dot" aria-hidden="true"><Check v-if="draft.repositoryMode === 'folder'" :size="12" /></span>
            </button>
          </div>
          <p class="mode-switch-note">切换仅影响后续归属，已有记忆保持原归属。</p>
        </section>

        <section v-if="settings && draft.repositoryMode === 'folder'" class="folder-roots-section" data-testid="folder-roots-section">
          <div class="repository-heading">
            <h2>项目文件夹</h2>
            <button type="button" class="button" :disabled="loading || saving" data-testid="add-folder-root" @click="addFolderRoot">
              <FolderPlus :size="15" />添加文件夹
            </button>
          </div>
          <p v-if="folderError" class="inline-error" role="alert">{{ folderError }}</p>
          <div v-if="draft.repositoryRoots.length" class="folder-roots-list">
            <article
              v-for="(root, index) in draft.repositoryRoots"
              :key="root.id || `${index}-${root.path}`"
              class="folder-root-row"
              :data-testid="`folder-root-${index}`"
            >
              <Folder :size="17" aria-hidden="true" />
              <div class="folder-root-meta">
                <strong>{{ folderName(root.path) }}</strong>
                <code :title="displayPath(root.path)">{{ displayPath(root.path) }}</code>
              </div>
              <span class="folder-sub-tag">包含子目录</span>
              <div class="folder-root-actions">
                <button
                  type="button"
                  class="text-button"
                  :disabled="loading || saving"
                  :data-testid="`edit-folder-root-${index}`"
                  @click="editFolderRoot(index)"
                ><Pencil :size="13" />编辑</button>
                <button
                  type="button"
                  class="text-button danger-text"
                  :disabled="loading || saving"
                  :data-testid="`remove-folder-root-${index}`"
                  @click="removeFolderRoot(index)"
                ><Trash2 :size="13" />移除</button>
              </div>
            </article>
          </div>
          <p v-else class="settings-empty" data-testid="folder-roots-empty">
            尚未选择项目根目录。添加后，子目录将自动匹配最具体的已配置根目录。
          </p>
        </section>

        <div class="workspace-dir-block">
          <header class="settings-section-title"><FolderOpen :size="18" /><h2>记忆库目录</h2></header>
          <p class="settings-path" data-testid="workspace-path">{{ displayPath(workspace.root) }}</p>
          <div class="settings-actions">
            <button type="button" class="button" :disabled="loading || saving" data-testid="migrate-workspace" @click="emit('chooseWorkspace')">
              <FolderOpen :size="15" />{{ loading ? '正在处理…' : '更改目录并迁移' }}
            </button>
            <button type="button" class="text-button" :disabled="loading || saving" data-testid="open-workspace" @click="emit('openWorkspace')">
              打开已有记忆库
            </button>
          </div>
        </div>

        <div class="repository-heading">
          <h2>{{ draft.repositoryMode === 'folder' ? '已有项目记忆' : 'Git 仓库' }}</h2>
          <button type="button" class="text-button" :disabled="loading || saving" @click="emit('addRepository')">
            <Plus :size="15" />接入仓库
          </button>
        </div>
        <div v-for="repo in workspace.repositories" :key="repo.id" class="repository-setting" @contextmenu.prevent="emit('repositoryMenu', $event, repo)">
          <Folder v-if="!repo.remote" :size="16" />
          <GitBranch v-else :size="16" />
          <div><h3>{{ repo.name }}</h3><p>{{ repo.remote || '文件夹归属' }}</p></div>
          <span>{{ repo.memoryCount }} 条记忆</span>
        </div>
        <p v-if="!workspace.repositories.length" class="settings-empty">暂无接入的仓库</p>
      </div>

      <aside class="settings-side-panel glass-surface">
        <h2>本地文件检查</h2>
        <div class="settings-actions file-check-actions">
          <button type="button" class="button" :disabled="loading || saving" @click="emit('refresh')">
            <RefreshCw :size="15" :class="{ spinning: loading }" />刷新记忆库
          </button>
          <button type="button" class="text-button" @click="showWorkspaceDirectory">
            <FolderOpen :size="15" />定位记忆库目录
          </button>
        </div>
        <details class="file-check-details">
          <summary>查看检查详情</summary>
          <ul v-if="workspace.warnings.length" class="file-check-list">
            <li v-for="warning in workspace.warnings" :key="warning">{{ warning }}</li>
          </ul>
          <p v-else>未发现问题</p>
        </details>
        <p v-if="refreshError || fileCheckError" class="inline-error" role="alert">{{ refreshError || fileCheckError }}</p>
      </aside>
    </section>

    <div v-show="tab === 'update'" class="settings-update"><AppUpdate /></div>
    <div v-if="tab === 'theme'" class="settings-embedded"><slot name="theme" :back="() => chooseTab('models')" /></div>
    <div v-if="tab === 'transfer'" class="settings-embedded"><slot name="transfer" :back="() => chooseTab('models')" /></div>

    <section v-if="settings" v-show="tab === 'archive'" class="settings-content-grid" data-testid="archive-settings">
      <div class="settings-main-panel">
        <header class="settings-section-title"><Archive :size="18" /><h2>自动归档</h2></header>
        <div class="settings-directory">
          <div class="settings-field-heading"><h3>Codex 数据目录</h3><button type="button" class="text-button" :disabled="saving || loading" @click="pickCodexDirectory"><FolderOpen :size="15" />选择目录</button></div>
          <p class="settings-path" data-testid="codex-directory">{{ displayPath(draft.codexDirectory) }}</p>
        </div>
        <div class="settings-directory">
          <div class="settings-field-heading"><h3>DeepSeek Harness 数据目录</h3><button type="button" class="text-button" :disabled="saving || loading" @click="pickHarnessDirectory"><FolderOpen :size="15" />选择目录</button></div>
          <p class="settings-path" data-testid="harness-directory">{{ displayPath(draft.harnessDirectory) || '尚未配置' }}</p>
        </div>
        <p v-if="directoryError" class="inline-error" role="alert">{{ directoryError }}</p>
        <fieldset class="archive-source-options" :disabled="saving || loading">
          <legend>归档来源</legend>
          <div>
            <label><input v-model="draft.archiveSources" type="checkbox" value="codex" data-testid="archive-source-codex" />Codex</label>
            <label><input v-model="draft.archiveSources" type="checkbox" value="harness" data-testid="archive-source-harness" />DeepSeek Harness</label>
          </div>
        </fieldset>
        <div class="settings-option-row">
          <div><h3>按需求或功能点归档</h3></div>
          <label class="toggle-label"><input v-model="draft.archiveEnabled" type="checkbox" role="switch" :disabled="saving || loading" data-testid="archive-enabled" /><span>{{ draft.archiveEnabled ? '已启用' : '已暂停' }}</span></label>
        </div>
        <div class="settings-option-row">
          <div><h3>关闭窗口后驻留托盘</h3></div>
          <label class="toggle-label"><input v-model="draft.runInBackground" type="checkbox" role="switch" :disabled="saving || loading" data-testid="run-in-background" /><span>{{ draft.runInBackground ? '已开启' : '已关闭' }}</span></label>
        </div>
      </div>
      <aside class="settings-side-panel glass-surface">
        <h2 class="settings-side-heading"><Clock3 :size="15" />归档起点</h2>
        <p class="archive-origin">{{ settings.archiveStartedAt ? dateTime(settings.archiveStartedAt) : '首次启用并保存时记录' }}</p>
      </aside>
    </section>

    <McpConnection
      v-show="tab === 'mcp'"
      :workspace-root="workspace.root"
      :archive="archive"
      :repository-roots="draft.repositoryRoots"
      @open-archive="emit('openArchive')"
    />

    <ApiKeyGuideDrawer v-if="guideProvider" :provider="guideProvider" @close="guideProvider = null" />
  </section>
</template>

<style scoped>
.integration-settings { scrollbar-gutter: stable; }
.settings-save { position: relative; }
.settings-save .button { min-inline-size: 118px; }
.settings-save-placeholder { visibility: hidden; }
.settings-save .draft-state { position: absolute; top: calc(100% + 6px); right: 0; margin: 0; line-height: 1.4; white-space: nowrap; }
.settings-tabs > button, .settings-tabs > button.active { font-weight: 500; }
.section-heading { font-size: var(--font-size-section); font-weight: 600; margin-bottom: 14px; }
.repository-mode-section { margin-bottom: 24px; padding-bottom: 20px; border-bottom: 1px solid var(--line); }
.repository-mode-cards { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 12px; }
.mode-card {
  display: flex; align-items: flex-start; gap: 12px; padding: 16px; text-align: left;
  border: 1px solid var(--line); border-radius: 14px; background: var(--bg);
}
.mode-card:hover:not(:disabled) { border-color: var(--accent-line); background: var(--soft); }
.mode-card.selected { border-color: var(--accent); background: var(--soft); }
.mode-card > svg { color: var(--muted); flex-shrink: 0; margin-top: 2px; }
.mode-card.selected > svg { color: var(--accent-text); }
.mode-card strong { display: block; font-size: 15px; font-weight: 600; margin-bottom: 4px; }
.mode-card.selected strong { color: var(--accent-text); }
.mode-card p { font-size: 12.5px; color: var(--muted); line-height: 1.5; }
.mode-radio-dot {
  margin-left: auto; width: 20px; height: 20px; flex-shrink: 0; border-radius: 50%;
  border: 1px solid var(--line); background: var(--bg); display: grid; place-items: center; color: #fff;
}
.mode-card.selected .mode-radio-dot { background: var(--accent); border-color: var(--accent); }
.mode-switch-note { margin-top: 12px; font-size: 12px; color: var(--muted); }
.folder-roots-section { margin-bottom: 26px; }
.folder-roots-list { display: grid; }
.folder-root-row {
  display: flex; align-items: center; gap: 12px; padding: 14px 0;
  border-bottom: 1px solid var(--line);
}
.folder-root-row > svg { color: var(--accent-text); flex-shrink: 0; }
.folder-root-meta { min-width: 0; flex: 1; display: grid; gap: 3px; }
.folder-root-meta strong { font-size: 14px; font-weight: 600; }
.folder-root-meta code { font: 12px/1.5 Menlo, Consolas, monospace; color: var(--muted); overflow-wrap: anywhere; }
.folder-sub-tag {
  font-size: 11.5px; padding: 3px 9px; border-radius: 999px;
  background: var(--side); border: 1px solid var(--line); color: var(--muted); white-space: nowrap;
}
.folder-root-actions { display: flex; align-items: center; gap: 4px; flex-shrink: 0; }
.folder-root-actions .text-button { font-size: 12px; padding: 5px 8px; }
.danger-text { color: var(--danger); }
.workspace-dir-block { padding-top: 8px; }
.file-check-actions { gap: 8px; }
.file-check-details { margin-top: 12px; color: var(--muted); font-size: var(--font-size-label); }
.file-check-details summary { cursor: pointer; padding: 6px 0; }
.file-check-list { margin: 12px 0 0; padding: 0; list-style: none; color: var(--warning); font-size: var(--font-size-label); line-height: 1.65; overflow-wrap: anywhere; }
.file-check-list li { padding: 8px 0; border-top: 1px solid var(--line); }
.archive-source-options { margin: 18px 0 0; padding: 0 0 18px; border: 0; border-bottom: 1px solid var(--line); }
.archive-source-options legend { padding: 0; margin-bottom: 12px; font-size: var(--font-size-body); font-weight: 550; }
.archive-source-options > div { display: flex; flex-wrap: wrap; gap: 12px 24px; }
.archive-source-options label { display: flex; align-items: center; gap: 8px; font-size: var(--font-size-label); }
.archive-source-options input { accent-color: var(--accent); }
@media (max-width: 700px) {
  .repository-mode-cards { grid-template-columns: 1fr; }
  .folder-root-row { flex-wrap: wrap; }
}
</style>
