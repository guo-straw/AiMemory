<script setup lang="ts">
import { displayPath } from '../paths';
import { computed, nextTick, reactive, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import {
  Check, ChevronRight, Copy, FilePenLine, FileWarning, FolderOpen, Plug,
  Play, RefreshCw, Square, Terminal, X,
} from 'lucide-vue-next';
import {
  checkMcpRules, chooseProjectDirectory, exportGeminiMcpLauncher, geminiDesktopMcpCommand, mcpConfigApply, mcpConfigPreview, mcpHttpStart,
  mcpHttpStatus, mcpHttpStop, mcpInfo, repositoryLinkCheckout, writeMcpRules,
} from '../api';
import type {
  ArchiveSource, ArchiveStatus, McpConfigClient, McpConfigPreview, McpConfigTarget, McpHttpStatus, McpInfo, Repository, RuleClient, RuleResult, RuleScope,
} from '../types';
import { clientMarks } from '../client-marks';
import { clientLabel } from '../usage';
import AppSelect from './AppSelect.vue';
import InlineHelp from './InlineHelp.vue';

const props = withDefaults(defineProps<{
  workspaceRoot: string;
  archive?: ArchiveStatus | null;
  repositories?: Repository[];
  active?: boolean;
  archiveDisabled?: boolean;
}>(), { active: true });

const emit = defineEmits<{ openArchive: []; openUsage: []; repositoryLinked: [repository: Repository] }>();
const archiveEnabled = defineModel<boolean>('archiveEnabled');
const archiveSources = defineModel<ArchiveSource[]>('archiveSources');

const info = ref<McpInfo | null>(null);
const status = ref<McpHttpStatus | null>(null);
const loading = ref(false);
const changing = ref(false);
const error = ref('');
const copyState = ref('');
const addressField = ref<HTMLInputElement>();
const cliConfigField = ref<HTMLTextAreaElement>();
const miniMaxCliConfig = computed(() => status.value?.url ? JSON.stringify({
  mcpServers: { knowtrace: { type: 'http', url: status.value.url } },
}, null, 2) : '');

const scope = ref<RuleScope>('project');
const repositoryId = ref('');
const selectedRepository = computed(() => props.repositories?.find(repo => repo.id === repositoryId.value));
const repositoryOptions = computed(() => (props.repositories ?? []).map(repo => ({ value: repo.id, label: repo.name })));
const projectPath = computed(() => scope.value === 'project' ? selectedRepository.value?.root ?? '' : '');
const missingProject = computed(() => scope.value === 'project' && !projectPath.value);
const linkingRepository = ref(false);
const linkError = ref('');
const scopeOptions = [
  { value: 'user', label: '用户级' },
  { value: 'project', label: '项目级' },
];

type ClientRuleState = {
  checking: boolean;
  writing: boolean;
  failed: boolean;
  verifiedAfterManual: boolean;
  result: RuleResult | null;
  checkError: string;
};

const rules = reactive<Record<RuleClient, ClientRuleState>>({
  codex: { checking: false, writing: false, failed: false, verifiedAfterManual: false, result: null, checkError: '' },
  harness: { checking: false, writing: false, failed: false, verifiedAfterManual: false, result: null, checkError: '' },
  minimax: { checking: false, writing: false, failed: false, verifiedAfterManual: false, result: null, checkError: '' },
  antigravity: { checking: false, writing: false, failed: false, verifiedAfterManual: false, result: null, checkError: '' },
});

const failureDrawerClient = ref<RuleClient | null>(null);
const detail = ref<RuleClient | 'service' | 'gemini' | null>(null);
const detailDialog = ref<HTMLElement>();
const detailTrigger = ref<HTMLElement>();
const configDraft = ref<{ target: McpConfigTarget; preview: McpConfigPreview } | null>(null);
const previewing = ref(false);
const writingConfig = ref(false);
const configError = ref('');
const configNotice = ref('');
const configChecks = ref<Partial<Record<McpConfigClient, { status: 'configured' | 'missing' | 'error'; detail?: string }>>>({});
let configCheckVersion = 0;
const configDialog = ref<HTMLElement>();
let configTrigger: HTMLElement | null = null;
const drawerCopyState = ref('');
const drawerOpenError = ref('');
const drawerCloseButton = ref<HTMLButtonElement>();
const clientActionButtons: Partial<Record<RuleClient, HTMLButtonElement | null>> = {};
let drawerPrevFocus: HTMLElement | null = null;

function setDrawerCloseButton(el: unknown) {
  drawerCloseButton.value = el && typeof el === 'object' && 'focus' in el ? (el as HTMLButtonElement) : undefined;
}

function setClientActionButton(client: RuleClient, el: unknown) {
  if (el && typeof el === 'object' && 'focus' in el) {
    clientActionButtons[client] = el as HTMLButtonElement;
  }
}

const activeDrawerState = computed(() => (failureDrawerClient.value ? rules[failureDrawerClient.value] : null));
const clientNames = { codex: 'Codex', harness: 'DeepSeek Harness', minimax: 'MiniMax Code', antigravity: 'Antigravity' } satisfies Record<RuleClient, string>;
const clients = Object.keys(clientNames) as RuleClient[];
const sourcesByClient: Record<RuleClient, ArchiveSource[]> = {
  codex: ['codex-cli', 'codex-app'], harness: ['harness'], minimax: ['minimax'], antigravity: ['antigravity-cli', 'antigravity-app'],
};
const archiveSourceLabels: Partial<Record<ArchiveSource, string>> = {
  'codex-cli': 'CLI', 'codex-app': '客户端', 'antigravity-cli': 'CLI', 'antigravity-app': '客户端',
};

function archiveSourceChecked(source: ArchiveSource) {
  return archiveSources.value?.includes(source)
    || (sourcesByClient.codex.includes(source) && archiveSources.value?.includes('codex'));
}

function changeArchiveSource(source: ArchiveSource, event: Event) {
  const selected = new Set(archiveSources.value);
  if (sourcesByClient.codex.includes(source) && selected.delete('codex')) {
    for (const codexSource of sourcesByClient.codex) selected.add(codexSource);
  }
  if ((event.target as HTMLInputElement).checked) selected.add(source);
  else selected.delete(source);
  archiveSources.value = [...selected];
}
const ruleWriting = computed(() => clients.some(client => rules[client].writing));
const targetBusy = computed(() => previewing.value || writingConfig.value || ruleWriting.value || linkingRepository.value);
const detailClient = computed(() => detail.value && detail.value in clientNames ? detail.value as RuleClient : null);
const detailTitle = computed(() => {
  if (detailClient.value) return clientNames[detailClient.value];
  if (detail.value === 'gemini') return 'Gemini';
  return '服务详情';
});
const geminiCommand = ref<string | null>(null);
const geminiCommandField = ref<HTMLInputElement>();
const exportingGemini = ref(false);
const geminiExportError = ref('');

watch(repositoryOptions, options => {
  if (options.some(option => option.value === repositoryId.value)) return;
  repositoryId.value = options.length === 1 ? options[0].value : '';
}, { immediate: true });

watch([scope, repositoryId], () => { linkError.value = ''; });

watch(() => props.workspaceRoot, () => {
  void refresh();
  if (isTauri()) void checkAllRules();
}, { immediate: true });

watch([scope, projectPath], () => {
  copyState.value = '';
  configNotice.value = '';
  configError.value = '';
  for (const client of clients) {
    Object.assign(rules[client], { checking: false, failed: false, verifiedAfterManual: false, result: null, checkError: '' });
  }
  if (isTauri()) void checkAllRules();
});

watch([() => props.active, () => status.value?.url, scope, projectPath], checkClientConfigs);

async function openDetail(panel: NonNullable<typeof detail.value>, event: MouseEvent) {
  detailTrigger.value = event.currentTarget as HTMLElement;
  copyState.value = '';
  detail.value = panel;
  await nextTick();
  detailDialog.value?.focus({ preventScroll: true });
}

function closeDetail() {
  if (exportingGemini.value) return;
  detail.value = null;
  copyState.value = '';
  void nextTick(() => detailTrigger.value?.focus({ preventScroll: true }));
}

watch(failureDrawerClient, (next, prev) => {
  if (next) {
    if (!prev) drawerPrevFocus = document.activeElement as HTMLElement | null;
    drawerCopyState.value = '';
    drawerOpenError.value = '';
  }
}, { flush: 'sync' });

watch(failureDrawerClient, (next, prev) => {
  if (next) {
    void nextTick(() => {
      if (failureDrawerClient.value === next) {
        drawerCloseButton.value?.focus({ preventScroll: true });
      }
    });
  } else {
    const target = drawerPrevFocus;
    drawerPrevFocus = null;
    void nextTick(() => {
      if (failureDrawerClient.value) return;
      if (target && target !== document.body && target.isConnected) {
        target.focus({ preventScroll: true });
      } else if (prev && clientActionButtons[prev]?.isConnected) {
        clientActionButtons[prev]?.focus({ preventScroll: true });
      }
    });
  }
}, { flush: 'post' });

async function refresh(recheck = false) {
  loading.value = true;
  error.value = '';
  try {
    const previousUrl = status.value?.url;
    status.value = await mcpHttpStatus();
    geminiCommand.value = await geminiDesktopMcpCommand();
    info.value = await mcpInfo();
    if (recheck && previousUrl === status.value.url) await checkClientConfigs();
  } catch (reason) {
    error.value = String(reason);
  } finally {
    loading.value = false;
  }
}

async function checkClientConfigs() {
  const version = ++configCheckVersion;
  configChecks.value = {};
  const selection = { scope: scope.value, projectPath: projectPath.value };
  if (!isTauri() || !props.active || !status.value?.url || missingProject.value) return;
  const clients: McpConfigClient[] = selection.scope === 'project' ? ['codex', 'minimax', 'antigravity'] : ['codex', 'antigravity'];
  await Promise.all(clients.map(async client => {
    try {
      const preview = await mcpConfigPreview({ ...selection, client });
      if (version !== configCheckVersion) return;
      configChecks.value[client] = { status: preview.action === 'configured' ? 'configured' : 'missing' };
    } catch (reason) {
      if (version === configCheckVersion) configChecks.value[client] = { status: 'error', detail: String(reason) };
    }
  }));
}

function configBadge(client: McpConfigClient) {
  if (scope.value === 'user' && client === 'minimax') return { label: '仅项目级', tone: 'muted' };
  if (missingProject.value) return { label: selectedRepository.value ? '待关联目录' : '待选择仓库', tone: 'muted' };
  switch (configChecks.value[client]?.status) {
    case 'configured': return { label: '已配置', tone: 'ok' };
    case 'missing': return { label: '未配置', tone: 'muted' };
    case 'error': return { label: '检查失败', tone: 'warn' };
    default: return { label: status.value?.url ? '检查中…' : '待检查', tone: 'muted' };
  }
}

async function exportGeminiLauncher() {
  exportingGemini.value = true;
  geminiExportError.value = '';
  try {
    const folder = await chooseProjectDirectory();
    if (!folder) return;
    geminiCommand.value = await exportGeminiMcpLauncher(folder);
    await nextTick();
    await copy(geminiCommand.value, geminiCommandField.value, 'Gemini 本地 MCP 命令已复制');
  } catch (reason) {
    geminiExportError.value = String(reason);
  } finally {
    exportingGemini.value = false;
  }
}

async function checkClientRule(client: RuleClient, manualVerify = false) {
  copyState.value = '';
  const state = rules[client];
  if (client === 'minimax' && scope.value === 'user') return;
  if (missingProject.value) {
    state.result = null;
    state.checkError = selectedRepository.value ? '请先关联仓库的本地目录' : '请先选择仓库';
    return;
  }
  state.checking = true;
  state.checkError = '';
  const selectedScope = scope.value;
  const selectedProject = projectPath.value;
  const matchesSelection = () => selectedScope === scope.value && selectedProject === projectPath.value;
  try {
    const res = await checkMcpRules(client, selectedScope, selectedProject);
    if (!matchesSelection()) return;
    state.result = res;
    if (res.written) {
      if (manualVerify && state.failed) state.verifiedAfterManual = true;
      state.failed = false;
      if (manualVerify && failureDrawerClient.value === client) {
        failureDrawerClient.value = null;
        copyState.value = `${clientNames[client]} 规则已手动写入并验证`;
      }
    }
  } catch (reason) {
    if (!matchesSelection()) return;
    const message = String(reason);
    state.checkError = message;
    if (manualVerify && state.result) {
      state.result = { ...state.result, written: false, error: message };
    }
  } finally {
    if (matchesSelection()) state.checking = false;
  }
}

async function checkAllRules() {
  await Promise.all(clients.map(client => checkClientRule(client)));
}

async function writeClientRule(client: RuleClient) {
  if (missingProject.value) return;
  copyState.value = '';
  const state = rules[client];
  state.writing = true;
  state.checkError = '';
  try {
    const res = await writeMcpRules(client, scope.value, projectPath.value);
    state.result = res;
    if (res.written) {
      state.failed = false;
      state.verifiedAfterManual = false;
      if (failureDrawerClient.value === client) failureDrawerClient.value = null;
      copyState.value = `${clientNames[client]} 规则已写入`;
    } else {
      state.failed = true;
      state.verifiedAfterManual = false;
      failureDrawerClient.value = client;
    }
  } catch (reason) {
    const message = String(reason);
    state.failed = true;
    state.verifiedAfterManual = false;
    state.result = {
      path: state.result?.path ?? '',
      rule: state.result?.rule ?? '',
      written: false,
      error: message,
    };
    failureDrawerClient.value = client;
  } finally {
    state.writing = false;
  }
}

async function linkRepositoryDirectory() {
  const repo = selectedRepository.value;
  if (!repo) return;
  linkingRepository.value = true;
  linkError.value = '';
  try {
    const chosen = await chooseProjectDirectory();
    if (chosen) emit('repositoryLinked', await repositoryLinkCheckout(repo.id, chosen));
  } catch (reason) {
    linkError.value = String(reason);
  } finally {
    linkingRepository.value = false;
  }
}

async function previewClientConfig(client: McpConfigClient) {
  if (missingProject.value) return;
  if (!configDraft.value) configTrigger = document.activeElement as HTMLElement | null;
  previewing.value = true;
  configError.value = '';
  configNotice.value = '';
  const target = { client, scope: scope.value, projectPath: projectPath.value };
  try {
    configDraft.value = { target, preview: await mcpConfigPreview(target) };
    await nextTick();
    configDialog.value?.focus();
  } catch (reason) {
    configError.value = String(reason);
  } finally {
    previewing.value = false;
  }
}

function closeConfigPreview() {
  if (writingConfig.value) return;
  configDraft.value = null;
  configError.value = '';
  void nextTick(() => configTrigger?.focus());
}

async function confirmClientConfig() {
  const draft = configDraft.value;
  if (!draft || draft.preview.action === 'configured' || writingConfig.value) return;
  writingConfig.value = true;
  configError.value = '';
  try {
    const result = await mcpConfigApply(draft.target, draft.preview.revision);
    void checkClientConfigs();
    configNotice.value = `${clientNames[draft.target.client]} 的 ${result.serverName} 已写入并回读确认`;
    configDraft.value = null;
    void nextTick(() => configTrigger?.focus());
  } catch (reason) {
    configError.value = String(reason);
    await nextTick();
    configDialog.value?.focus();
  } finally {
    writingConfig.value = false;
  }
}

async function openRuleFolder(path: string) {
  drawerOpenError.value = '';
  try {
    await revealItemInDir(path);
  } catch (reason) {
    drawerOpenError.value = String(reason);
  }
}

function clientBadge(client: RuleClient) {
  if (client === 'minimax' && scope.value === 'user') return { label: '仅项目级', tone: 'muted' };
  const state = rules[client];
  if (state.failed) return { label: '写入失败', tone: 'warn' };
  if (state.verifiedAfterManual) return { label: '手动写入已验证', tone: 'ok' };
  if (state.result?.written) return { label: '已写入', tone: 'ok' };
  return { label: '待写入', tone: 'muted' };
}

const latestWriteback = computed(() => {
  const turn = props.archive?.recentTurns.find(item => item.client === detailClient.value && item.status === 'saved' && item.archiveSource === 'assistant');
  return turn ? new Date(turn.completedAt).toLocaleString('zh-CN', { hour12: false }) : '';
});

async function toggleService() {
  changing.value = true;
  error.value = '';
  copyState.value = '';
  try {
    status.value = await (status.value?.running ? mcpHttpStop() : mcpHttpStart());
  } catch (reason) {
    error.value = String(reason);
    status.value = await mcpHttpStatus().catch(() => null);
  } finally {
    changing.value = false;
  }
}

async function copy(text: string, field: HTMLInputElement | HTMLTextAreaElement | undefined, message: string, isDrawer = false) {
  try {
    await navigator.clipboard.writeText(text);
    if (isDrawer) drawerCopyState.value = message;
    else copyState.value = message;
  } catch {
    field?.focus();
    field?.select();
    if (isDrawer) drawerCopyState.value = '请手动复制选中内容';
    else copyState.value = '请复制选中的内容';
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.defaultPrevented || event.isComposing) return;
  const dialog = event.currentTarget as HTMLElement;
  if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    if (configDraft.value) closeConfigPreview();
    else if (failureDrawerClient.value) failureDrawerClient.value = null;
    else closeDetail();
  } else if (event.key === 'Tab') {
    const focusable = [...dialog.querySelectorAll<HTMLElement>('button:not(:disabled), input:not(:disabled), textarea:not(:disabled), a[href], summary')]
      .filter(element => element.getClientRects().length > 0);
    const first = focusable[0];
    const last = focusable.at(-1);
    if (event.shiftKey && (document.activeElement === first || document.activeElement === dialog)) {
      event.preventDefault();
      last?.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first?.focus();
    }
  }
}

</script>

<template>
  <section class="mcp-settings" data-testid="mcp-settings">
    <div class="mcp-main" :inert="detail !== null || configDraft !== null || failureDrawerClient !== null">
      <header class="settings-section-title"><Terminal :size="18" /><h2>MCP 接入</h2></header>

      <section class="mcp-http-panel" aria-labelledby="mcp-http-heading">
        <div class="mcp-service-title">
          <h3 id="mcp-http-heading">本机服务</h3>
          <span class="mcp-status" :class="{ connected: status?.running }" role="status" data-testid="mcp-http-status">
            <i />{{ status ? (status.running ? '运行中' : '未启动') : '待检查' }}
          </span>
        </div>
        <div class="mcp-address-row mcp-service-address">
          <input
            ref="addressField"
            :value="status?.url ?? ''"
            readonly
            spellcheck="false"
            aria-label="MCP HTTP 地址"
            data-testid="mcp-http-url"
          />
          <button type="button" class="button" :disabled="!status?.running || changing" @click="copy(status!.url, addressField, '地址已复制')" data-testid="copy-mcp-http-url">
            <Copy :size="14" />复制地址
          </button>
        </div>
        <div class="mcp-service-actions">
          <button type="button" class="button" :class="{ primary: !status?.running }" :disabled="loading || changing || !status" @click="toggleService" data-testid="mcp-http-toggle">
            <Square v-if="status?.running" :size="13" /><Play v-else :size="13" />
            {{ changing ? (status?.running ? '正在停止…' : '正在启动…') : (status?.running ? '停止' : '启动') }}
          </button>
          <button type="button" class="icon-button" data-testid="mcp-refresh-status" aria-label="刷新状态" title="刷新状态" :disabled="loading || changing" @click="refresh(true)">
            <RefreshCw :size="15" :class="{ spinning: loading }" />
          </button>
          <button type="button" class="text-button" data-testid="mcp-service-details" @click="openDetail('service', $event)">服务详情</button>
        </div>
      </section>

      <section class="mcp-assistant-section" :class="{ 'with-archive': archiveSources }" aria-labelledby="mcp-assistant-heading">
        <div class="mcp-rules-header">
          <h3 id="mcp-assistant-heading">助手</h3>
          <div class="mcp-header-controls">
            <div class="mcp-scope-control">
              <span id="mcp-scope-label">写入范围</span>
              <InlineHelp label="写入范围说明" align-end data-testid="mcp-scope-help">
                项目级适用于所选仓库，用户级适用于本机的所有项目。MiniMax Code 仅支持项目级。
              </InlineHelp>
              <AppSelect v-model="scope" :options="scopeOptions" aria-labelledby="mcp-scope-label"
                :disabled="targetBusy" data-testid="mcp-rule-scope" />
            </div>
            <div v-if="scope === 'project'" class="mcp-project-control">
              <AppSelect v-model="repositoryId" :options="repositoryOptions" aria-label="仓库"
                :placeholder="repositoryOptions.length ? '选择仓库' : '暂无仓库'" :disabled="targetBusy" data-testid="mcp-project-repository" />
              <button v-if="selectedRepository?.remote" type="button" :class="projectPath ? 'icon-button' : 'text-button'"
                :aria-label="projectPath ? '更换关联目录' : '关联本地目录'"
                :title="projectPath ? displayPath(projectPath) : undefined"
                :disabled="targetBusy" data-testid="mcp-link-repository" @click="linkRepositoryDirectory">
                <FolderOpen :size="16" /><template v-if="!projectPath">关联目录</template>
              </button>
            </div>
          </div>
        </div>
        <p v-if="linkError" class="inline-error" role="alert">{{ linkError }}</p>
        <div v-if="archiveSources" class="mcp-archive-bar">
          <label class="toggle-label">
            <input v-model="archiveEnabled" type="checkbox" role="switch" :disabled="archiveDisabled"
              aria-label="自动归档总开关" data-testid="archive-enabled" />
            <span>{{ archiveEnabled ? '自动归档已启用' : '自动归档已暂停' }}</span>
          </label>
          <div class="mcp-archive-links">
            <slot name="archive-status" />
            <button type="button" class="text-button" @click="emit('openArchive')">查看归档</button>
            <button type="button" class="text-button" @click="emit('openUsage')">查看会话用量</button>
          </div>
        </div>
        <div class="mcp-list-columns" aria-hidden="true">
          <span>客户端</span><span>MCP</span><span>助手规则</span><span v-if="archiveSources">自动归档</span><span />
        </div>
        <div class="mcp-client-list" data-testid="mcp-rules-section">
          <article v-for="key in clients" :key="key" class="mcp-client-row" :data-testid="`mcp-client-${key}`">
            <header class="mcp-client-head">
              <img class="mcp-client-icon" :src="clientMarks[key]" width="30" height="30" alt="" />
              <div><h4>{{ clientNames[key] }}</h4><small v-if="key === 'antigravity' && !archiveSources" class="mcp-client-scope">CLI 与客户端</small></div>
            </header>
            <div class="mcp-row-status">
              <span class="mcp-mobile-label">MCP</span>
              <template v-if="key === 'harness'">
                <span class="rule-badge">手动接入</span>
                <InlineHelp label="DeepSeek Harness 接入说明" data-testid="mcp-harness-help">
                  在 DeepSeek Harness 中添加 Streamable HTTP 服务并粘贴本机地址。
                </InlineHelp>
              </template>
              <span v-else class="rule-badge" :class="configBadge(key).tone" :data-testid="`mcp-config-state-${key}`">{{ configBadge(key).label }}</span>
            </div>
            <div class="mcp-row-status mcp-rule-actions">
              <template v-if="key !== 'minimax' || scope === 'project'">
                <span class="mcp-mobile-label">助手规则</span>
                <span class="rule-badge" :class="clientBadge(key).tone" :data-testid="`mcp-rule-state-${key}`">{{ clientBadge(key).label }}</span>
                <button v-if="rules[key].failed" :ref="el => setClientActionButton(key, el)"
                  type="button" class="text-button" :data-testid="`mcp-manual-rule-${key}`" @click="failureDrawerClient = key"
                >手动写入</button>
                <button v-else :ref="el => setClientActionButton(key, el)" type="button" class="text-button"
                  :disabled="targetBusy || missingProject || rules[key].checking"
                  :data-testid="`mcp-write-rule-${key}`" @click="writeClientRule(key)"
                ><FilePenLine :size="14" />{{ rules[key].writing ? '写入中…' : rules[key].result?.written ? '更新规则' : '写入规则' }}</button>
              </template>
            </div>
            <div v-if="archiveSources" class="mcp-source-controls">
              <span class="mcp-mobile-label">自动归档</span>
              <label v-for="source in sourcesByClient[key]" :key="source">
                <input :checked="archiveSourceChecked(source)" type="checkbox" :disabled="archiveDisabled"
                  :aria-label="`${clientLabel(source)} 自动归档`" :data-testid="`archive-source-${source}`" @change="changeArchiveSource(source, $event)" />
                <span v-if="archiveSourceLabels[source]">{{ archiveSourceLabels[source] }}</span>
              </label>
            </div>
            <div class="mcp-row-actions">
              <button
                v-if="key === 'harness'" type="button" class="button" :disabled="!status?.running" data-testid="mcp-harness-copy-address"
                @click="copy(status!.url, addressField, 'DeepSeek Harness MCP 地址已复制')"
              >复制地址</button>
              <button
                v-else-if="key !== 'minimax' || scope === 'project'" type="button" class="button"
                :disabled="targetBusy || missingProject || changing || !status"
                :data-testid="`mcp-configure-${key}`"
                @click="previewClientConfig(key)"
              >{{ configChecks[key]?.status === 'configured' ? '查看配置' : '预览并配置' }}</button>
              <button type="button" class="text-button" :aria-label="`查看 ${clientNames[key]} 详情`" :data-testid="`mcp-details-${key}`"
                @click="openDetail(key, $event)"
              >详情<ChevronRight :size="14" /></button>
            </div>
          </article>

          <article v-if="geminiCommand || archiveSources" class="mcp-client-row" data-testid="mcp-client-gemini-app">
            <header class="mcp-client-head">
              <img class="mcp-client-icon" :src="clientMarks.gemini" width="30" height="30" alt="" />
              <h4>Gemini</h4>
            </header>
            <div class="mcp-row-status" :class="{ 'mcp-empty-cell': !geminiCommand }">
              <span class="mcp-mobile-label">MCP</span>
              <span v-if="geminiCommand" class="rule-badge" data-testid="mcp-config-state-gemini-app">客户端 · 本地 MCP</span>
            </div>
            <div class="mcp-empty-cell" />
            <div v-if="archiveSources" class="mcp-source-controls">
              <span class="mcp-mobile-label">自动归档</span>
              <label>
                <input v-model="archiveSources" type="checkbox" value="gemini" :disabled="archiveDisabled"
                  aria-label="Gemini CLI 自动归档" data-testid="archive-source-gemini" />
                <span>CLI</span>
              </label>
              <label class="mcp-unavailable-source">
                <input type="checkbox" disabled aria-label="Gemini 客户端自动归档" aria-describedby="gemini-app-archive-note" data-testid="archive-source-gemini-app" />
                <span>客户端</span>
              </label>
              <InlineHelp label="Gemini 客户端归档说明">
                <span id="gemini-app-archive-note">Gemini 客户端没有可供知迹读取的本机会话日志。</span>
              </InlineHelp>
            </div>
            <div class="mcp-row-actions" :class="{ 'mcp-empty-cell': !geminiCommand }">
              <button v-if="geminiCommand" type="button" class="button" data-testid="mcp-details-gemini" @click="openDetail('gemini', $event)">接入<ChevronRight :size="14" /></button>
            </div>
          </article>
        </div>
      </section>

      <p v-if="error || status?.error || configError" class="inline-error" role="alert">{{ error || status?.error || configError }}</p>
      <p v-if="configNotice" class="config-notice" role="status" data-testid="mcp-config-notice">{{ configNotice }}</p>
      <p v-if="copyState" class="mcp-copy-feedback" role="status">{{ copyState }}</p>
    </div>

    <div v-if="detail" v-show="!failureDrawerClient && !configDraft" class="rule-drawer-backdrop" @pointerdown.self="closeDetail">
      <aside ref="detailDialog" class="rule-drawer glass-raised" role="dialog" aria-modal="true" tabindex="-1"
        aria-labelledby="mcp-detail-title" data-testid="mcp-detail-dialog" @keydown="onKeydown">
        <header class="rule-drawer-head">
          <h2 id="mcp-detail-title" class="mcp-detail-title">{{ detailTitle }}</h2>
          <button type="button" class="drawer-close-btn" aria-label="关闭详情" data-testid="mcp-close-detail" @click="closeDetail">
            <X :size="16" />
          </button>
        </header>

        <dl v-if="detail === 'service'" class="mcp-detail-list">
          <div><dt>传输协议</dt><dd>Streamable HTTP</dd></div>
          <div><dt>服务范围</dt><dd>仅当前电脑</dd></div>
          <div><dt>启动方式</dt><dd>随知迹启动</dd></div>
          <template v-if="info">
            <div><dt>配置目录</dt><dd><code>{{ displayPath(info.dataDirectory) }}</code></dd></div>
            <div><dt>记忆库</dt><dd><code>{{ displayPath(info.vaultRoot) }}</code></dd></div>
          </template>
        </dl>

        <template v-else-if="detail === 'gemini'">
          <div class="rule-manual-box">
            <p>在 Gemini 桌面客户端打开「连接器 → 自定义 → 本地 MCP」，名称填 KnowTrace，再粘贴启动命令。</p>
            <div class="field">
              <label for="mcp-gemini-command">启动命令</label>
              <div class="mcp-address-row">
                <input id="mcp-gemini-command" ref="geminiCommandField" :value="geminiCommand ?? ''" aria-label="Gemini 本地 MCP 启动命令" readonly spellcheck="false" />
                <button type="button" class="button" :disabled="!geminiCommand" data-testid="mcp-gemini-copy-command"
                  @click="copy(geminiCommand!, geminiCommandField, 'Gemini 本地 MCP 命令已复制')"
                ><Copy :size="14" />复制命令</button>
              </div>
            </div>
            <button type="button" class="button mcp-detail-action" :disabled="exportingGemini" data-testid="mcp-gemini-export" @click="exportGeminiLauncher">
              <FolderOpen :size="14" />导出到 Gemini 已连接的文件夹
            </button>
            <p v-if="geminiExportError" class="inline-error" role="alert">{{ geminiExportError }}</p>
          </div>
        </template>

        <template v-else-if="detailClient">
          <p v-if="detailClient !== 'harness' && configChecks[detailClient]?.status === 'error'" class="inline-error" role="alert">{{ configChecks[detailClient]?.detail }}</p>

          <div class="rule-manual-box">
            <div class="mcp-detail-heading">
              <h3>助手规则</h3>
              <span class="rule-badge" :class="clientBadge(detailClient).tone">{{ clientBadge(detailClient).label }}</span>
            </div>
            <div v-if="detailClient !== 'minimax' || scope === 'project'" class="rule-target-row">
              <code :data-testid="`mcp-rule-path-${detailClient}`">
                {{ rules[detailClient].result?.path ? displayPath(rules[detailClient].result!.path) : (rules[detailClient].checkError || '尚未检查') }}
              </code>
            </div>
          </div>

          <slot name="client-directory" :client="detailClient" />

          <details v-if="detailClient === 'minimax'" class="mcp-cli-section" data-testid="minimax-cli-config">
            <summary>手动配置 MCP</summary>
            <p class="muted">合并到项目根目录的 <code>.mcp.json</code>，然后在 <code>mcode</code> 中运行 <code>/mcp</code> 查看。</p>
            <textarea ref="cliConfigField" :value="miniMaxCliConfig" aria-label="MiniMax Code CLI 配置" rows="7" readonly spellcheck="false" />
            <button type="button" class="button" :disabled="!miniMaxCliConfig" @click="copy(miniMaxCliConfig, cliConfigField, 'MiniMax Code CLI 配置已复制')">
              <Copy :size="14" />复制配置
            </button>
          </details>
          <div v-else class="mcp-writeback-detail">
            <span>{{ latestWriteback ? `最近写回 ${latestWriteback}` : '尚无写回记录' }}</span>
            <button type="button" class="text-button" @click="closeDetail(); emit('openArchive')">查看归档<ChevronRight :size="14" /></button>
          </div>
        </template>

        <p v-if="copyState" class="mcp-copy-feedback" role="status">{{ copyState }}</p>
      </aside>
    </div>

    <div v-if="configDraft" class="rule-drawer-backdrop" @pointerdown.self="closeConfigPreview">
      <aside ref="configDialog" class="rule-drawer glass-raised" role="dialog" aria-modal="true" tabindex="-1"
        aria-labelledby="mcp-config-preview-title" data-testid="mcp-config-preview-dialog" @keydown="onKeydown">
        <header class="rule-drawer-head">
          <div class="rule-drawer-title">
            <Plug :size="22" aria-hidden="true" />
            <div>
              <h2 id="mcp-config-preview-title">配置 {{ clientNames[configDraft.target.client] }} MCP</h2>
              <span class="rule-client-pill">{{ configDraft.target.scope === 'project' ? '项目级' : '用户级' }}</span>
            </div>
          </div>
          <button type="button" class="drawer-close-btn" aria-label="关闭预览" :disabled="writingConfig" @click="closeConfigPreview"><X :size="16" /></button>
        </header>
        <div class="rule-target-box">
          <label>{{ configDraft.preview.action === 'create' ? '将新建的配置文件' : '目标配置文件' }}</label>
          <div class="rule-target-row"><code data-testid="mcp-config-target">{{ displayPath(configDraft.preview.path) }}</code></div>
        </div>
        <div v-if="configDraft.preview.action === 'configured'" class="rule-manual-box">
          <h3>已配置</h3>
          <p>现有的 <code>{{ configDraft.preview.serverName }}</code> 已指向知迹的本机地址。</p>
        </div>
        <div v-else class="rule-manual-box">
          <h3>新增配置</h3>
          <pre data-testid="mcp-config-snippet">{{ configDraft.preview.snippet }}</pre>
          <p v-if="configDraft.preview.action === 'append'" class="rule-manual-hint">新增此服务后，现有配置继续保留。</p>
        </div>
        <p v-if="configError" class="inline-error" role="alert">{{ configError }}</p>
        <p v-if="configDraft.target.client === 'codex' && configDraft.target.scope === 'project'" class="muted">Codex 在受信任的项目中加载此配置。</p>
        <div class="config-preview-actions">
          <button type="button" class="button" :disabled="writingConfig" @click="closeConfigPreview">{{ configDraft.preview.action === 'configured' ? '关闭' : '取消' }}</button>
          <button v-if="configError" type="button" class="button primary" :disabled="previewing"
            @click="previewClientConfig(configDraft.target.client)">重新预览</button>
          <button v-else-if="configDraft.preview.action !== 'configured'" type="button" class="button primary"
            :disabled="writingConfig || previewing" data-testid="mcp-config-confirm" @click="confirmClientConfig"
          >{{ writingConfig ? '正在写入…' : '写入配置' }}</button>
        </div>
      </aside>
    </div>

    <div v-if="failureDrawerClient && activeDrawerState?.result" class="rule-drawer-backdrop" @pointerdown.self="failureDrawerClient = null">
      <aside
        class="rule-drawer glass-raised"
        role="dialog"
        aria-modal="true"
        tabindex="-1"
        aria-labelledby="rule-failure-title"
        data-testid="mcp-rule-failure-drawer"
        @keydown="onKeydown"
      >
        <header class="rule-drawer-head">
          <div class="rule-drawer-title">
            <FileWarning :size="22" aria-hidden="true" />
            <div>
              <h2 id="rule-failure-title">规则写入失败</h2>
              <span class="rule-client-pill">{{ clientNames[failureDrawerClient] }}</span>
            </div>
          </div>
          <button :ref="setDrawerCloseButton" type="button" class="drawer-close-btn" aria-label="关闭抽屉" @click="failureDrawerClient = null">
            <X :size="16" />
          </button>
        </header>

        <div class="rule-error-banner" role="alert" data-testid="mcp-rule-error-reason">
          <strong>{{ activeDrawerState.result.error || '无法自动写入规则文件' }}</strong>
        </div>

        <div class="rule-target-box">
          <label>目标文件</label>
          <div class="rule-target-row">
            <code data-testid="mcp-rule-failure-path">{{ displayPath(activeDrawerState.result.path) }}</code>
            <button
              v-if="activeDrawerState.result.path"
              type="button"
              class="button"
              @click="openRuleFolder(activeDrawerState.result.path)"
            ><FolderOpen :size="14" />打开所在文件夹</button>
          </div>
          <p v-if="drawerOpenError" class="inline-error" role="alert">{{ drawerOpenError }}</p>
        </div>

        <div class="rule-manual-box">
          <h3>手动写入</h3>
          <p>将规则粘贴到目标文件末尾并保存，然后重新检查。</p>
          <pre data-testid="mcp-rule-block">{{ activeDrawerState.result.rule }}</pre>
          <button
            type="button"
            class="button primary rule-copy-btn"
            data-testid="mcp-copy-rule-block"
            @click="copy(activeDrawerState.result.rule, undefined, '规则已复制，保存后请检查写入结果', true)"
          ><Copy :size="15" />复制规则</button>
          <p v-if="drawerCopyState" class="mcp-copy-feedback" role="status">{{ drawerCopyState }}</p>
        </div>

        <footer class="rule-drawer-footer">
          <button
            type="button"
            class="button"
            :disabled="activeDrawerState.writing"
            data-testid="mcp-retry-write-rule"
            @click="writeClientRule(failureDrawerClient)"
          ><RefreshCw :size="14" :class="{ spinning: activeDrawerState.writing }" />重试写入</button>
          <button
            type="button"
            class="button"
            :disabled="activeDrawerState.checking"
            data-testid="mcp-check-write-rule"
            @click="checkClientRule(failureDrawerClient, true)"
          ><Check :size="14" />检查写入结果</button>
        </footer>
      </aside>
    </div>
  </section>
</template>

<style scoped>
.mcp-settings { max-width: 1100px; }
.mcp-main { display: grid; gap: 16px; container-type: inline-size; min-width: 0; }

.mcp-http-panel, .mcp-assistant-section {
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: 14px;
  background: var(--bg);
}
.mcp-http-panel {
  display: grid;
  grid-template-columns: auto minmax(0, 1fr) auto;
  align-items: center;
  gap: 12px 16px;
}
.mcp-service-title, .mcp-service-actions, .mcp-rules-header, .mcp-row-actions, .mcp-detail-heading, .mcp-writeback-detail {
  display: flex;
  align-items: center;
  gap: 8px;
}
.mcp-service-title h3, .mcp-rules-header h3 {
  margin: 0;
  font-size: var(--font-size-section);
  font-weight: 600;
}
.mcp-service-actions { justify-content: flex-end; }
.mcp-status {
  display: inline-flex; align-items: center; gap: 6px; padding: 3px 9px;
  border: 1px solid var(--line); border-radius: 999px; white-space: nowrap;
  color: var(--muted); font-size: var(--font-size-label); background: var(--side);
}
.mcp-status i { width: 6px; height: 6px; border-radius: 50%; background: var(--faint); }
.mcp-status.connected {
  color: var(--success);
  background: color-mix(in srgb, var(--bg), var(--success) 10%);
  border-color: color-mix(in srgb, var(--line), var(--success) 35%);
}
.mcp-status.connected i { background: var(--success); }

.mcp-address-row { display: flex; align-items: stretch; gap: 8px; min-width: 0; }
.mcp-address-row input {
  flex: 1; min-width: 0; width: 0; padding: 8px 10px;
  border: 1px solid var(--line); border-radius: var(--radius-control);
  background: var(--side); color: var(--fg); font: 12px/1.5 Menlo, Consolas, monospace;
}
.mcp-rules-header { justify-content: space-between; flex-wrap: wrap; margin-bottom: 10px; }
.mcp-header-controls { display: flex; flex: 1; align-items: center; justify-content: flex-end; flex-wrap: wrap; gap: 10px 14px; min-width: 0; }
.mcp-scope-control { display: flex; align-items: center; gap: 7px; font-size: var(--font-size-label); white-space: nowrap; }
.mcp-project-control { display: flex; align-items: center; gap: 6px; min-width: 0; max-width: 100%; }
.mcp-project-control .app-select { width: min(172px, 100%); }
.mcp-project-control button ~ button { flex-shrink: 0; white-space: nowrap; }
.mcp-archive-bar, .mcp-archive-links { display: flex; align-items: center; flex-wrap: wrap; gap: 8px; }
.mcp-archive-bar { justify-content: space-between; padding: 6px 0 10px; }
.mcp-archive-links .text-button { padding-inline: 6px; font-size: var(--font-size-label); }
.mcp-source-controls { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 10px; }
.mcp-source-controls label { display: inline-flex; align-items: center; gap: 4px; font-size: var(--font-size-label); white-space: nowrap; cursor: pointer; }
.mcp-source-controls input { accent-color: var(--accent); margin: 0; }
.mcp-source-controls .mcp-unavailable-source { color: var(--muted); cursor: default; }
.mcp-list-columns, .mcp-client-row {
  display: grid;
  grid-template-columns: minmax(145px, 1.35fr) minmax(105px, .75fr) minmax(220px, 1.1fr) minmax(190px, 1fr);
  gap: 10px;
  align-items: center;
  padding: 10px 6px;
}
.with-archive :is(.mcp-list-columns, .mcp-client-row) {
  grid-template-columns: minmax(124px, 1fr) minmax(112px, 1fr) minmax(153px, 1.15fr) minmax(130px, 1.05fr) minmax(166px, 1.2fr);
}
.mcp-list-columns { color: var(--muted); font-size: var(--font-size-label); }
.mcp-client-row { min-width: 0; min-height: 62px; border-top: 1px solid var(--line); }
.mcp-client-head, .mcp-row-status { display: flex; align-items: center; gap: 8px; min-width: 0; }
.mcp-client-icon { display: block; flex-shrink: 0; object-fit: contain; }
.mcp-client-head h4 { margin: 0; overflow-wrap: anywhere; font-size: var(--font-size-body); font-weight: 600; }
.mcp-client-scope { display: block; color: var(--muted); font-size: var(--font-size-label); }
.mcp-rule-actions { flex-wrap: wrap; }
.mcp-rule-actions .text-button { white-space: nowrap; }
.mcp-row-actions { justify-content: flex-end; flex-wrap: wrap; }
.mcp-mobile-label { display: none; color: var(--muted); font-size: var(--font-size-label); }

.rule-badge {
  display: inline-flex; align-items: center; width: fit-content;
  padding: 2px 9px; border-radius: 999px; font-size: 11.5px; font-weight: 550;
  border: 1px solid var(--line); background: var(--side); color: var(--muted); white-space: nowrap;
}
.rule-badge.ok {
  background: color-mix(in srgb, var(--bg), var(--success) 10%);
  border-color: color-mix(in srgb, var(--line), var(--success) 35%);
  color: var(--success);
}
.rule-badge.warn { background: var(--warning-soft); border-color: var(--warning-line); color: var(--warning); }

.config-notice, .mcp-copy-feedback { margin: 0; font-size: var(--font-size-label); line-height: 1.5; }
.config-notice { color: var(--success); }
.mcp-copy-feedback { color: var(--accent-text); }
.config-preview-actions {
  margin-top: auto; padding-top: 16px; display: flex; justify-content: flex-end;
  gap: 10px; flex-wrap: wrap; border-top: 1px solid var(--line);
}
[data-testid='mcp-config-preview-dialog'] .rule-drawer-title > svg { color: var(--accent-text); }
.mcp-detail-title { margin: 0; font-size: 22px; font-weight: 650; }
.mcp-detail-list { display: grid; gap: 0; margin: 0; }
.mcp-detail-list > div {
  display: grid; grid-template-columns: minmax(80px, auto) minmax(0, 1fr); gap: 12px;
  padding: 10px 0; border-bottom: 1px solid var(--line); font-size: var(--font-size-label);
}
.mcp-detail-list dt { color: var(--muted); }
.mcp-detail-list dd { margin: 0; overflow-wrap: anywhere; }
.mcp-detail-heading { justify-content: space-between; }
.mcp-detail-action { justify-self: start; }
.mcp-writeback-detail {
  justify-content: space-between; padding-top: 12px; border-top: 1px solid var(--line);
  color: var(--muted); font-size: var(--font-size-label);
}
.mcp-cli-section { padding-top: 12px; border-top: 1px solid var(--line); font-size: var(--font-size-label); }
.mcp-cli-section summary { cursor: pointer; width: fit-content; font-weight: 500; }
.mcp-cli-section[open] > * + * { margin-top: 8px; }
.mcp-cli-section textarea { width: 100%; resize: vertical; font: 12px/1.5 Menlo, Consolas, monospace; }

@container (max-width: 765px) {
  .mcp-http-panel { grid-template-columns: 1fr auto; }
  .mcp-service-address { grid-column: 1 / -1; grid-row: 2; }
}
@container (max-width: 780px) {
  .mcp-list-columns { display: none; }
  .mcp-empty-cell { display: none; }
  .mcp-client-row, .with-archive .mcp-client-row { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 10px; }
  .mcp-source-controls { grid-column: 1 / -1; }
  .mcp-client-head { grid-column: 1 / -1; }
  .mcp-mobile-label { display: inline; }
  .mcp-row-actions { grid-column: 1 / -1; justify-content: flex-start; }
  .mcp-header-controls { flex: 1 1 100%; justify-content: flex-start; }
  .mcp-scope-control :deep(.inline-help-tooltip) { inset-inline: 0 auto; }
}
@container (max-width: 380px) {
  .mcp-client-row, .with-archive .mcp-client-row { grid-template-columns: minmax(0, 1fr); }
}

.rule-drawer-backdrop {
  position: fixed; inset: 0; z-index: 40; display: flex; justify-content: flex-end;
  padding: 16px; background: rgba(24, 48, 68, 0.27);
}
.rule-drawer {
  width: min(560px, 100%); height: 100%; display: flex; flex-direction: column; gap: 18px;
  padding: 24px 28px; border-radius: 24px; background: var(--bg); border: 1px solid var(--line); overflow-y: auto;
}
.rule-drawer-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.rule-drawer-title { display: flex; align-items: flex-start; gap: 12px; }
.rule-drawer-title > svg { color: var(--warning); margin-top: 4px; flex-shrink: 0; }
.rule-drawer-title h2 { font-size: 22px; font-weight: 650; margin: 0 0 8px; }
.rule-client-pill {
  display: inline-block; padding: 3px 10px; border-radius: 999px; font-size: 12px;
  background: var(--side); border: 1px solid var(--line); color: var(--muted);
}
.drawer-close-btn {
  width: 32px; height: 32px; display: grid; place-items: center;
  border: 1px solid var(--line); border-radius: 50%; background: var(--side); color: var(--muted);
}
.rule-error-banner {
  padding: 12px 16px; border-radius: 12px; background: var(--warning-soft);
  border: 1px solid var(--warning-line); color: var(--warning);
}
.rule-error-banner strong { display: block; font-size: 13.5px; overflow-wrap: anywhere; }
.rule-target-box { display: grid; gap: 8px; }
.rule-target-box label { font-size: 12px; font-weight: 600; color: var(--muted); }
.rule-target-row {
  display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap;
  padding: 8px 10px 8px 14px; border: 1px solid var(--line); border-radius: 11px; background: var(--side);
}
.rule-target-row code { font: 12px/1.5 Menlo, Consolas, monospace; overflow-wrap: anywhere; flex: 1; }
.rule-manual-box { display: grid; gap: 10px; }
.rule-manual-box h3 { font-size: 16px; font-weight: 600; }
.rule-manual-box p { font-size: 13px; color: var(--muted); }
.rule-manual-box pre {
  margin: 0; padding: 14px 16px; border: 1px solid var(--line); border-radius: 12px;
  background: var(--side); font: 12px/1.75 Menlo, Consolas, monospace; white-space: pre-wrap; overflow-wrap: anywhere;
}
.rule-copy-btn { width: 100%; min-height: 40px; }
.rule-manual-hint { font-size: 12px; color: var(--muted); }
.rule-drawer-footer {
  margin-top: auto; padding-top: 16px; border-top: 1px solid var(--line);
  display: grid; grid-template-columns: 1fr 1fr; gap: 12px;
}

@media (max-width: 480px) {
  .mcp-service-actions { width: 100%; justify-content: space-between; }
  .mcp-address-row { flex-direction: column; }
  .mcp-address-row input { width: 100%; flex: auto; }
}
</style>
