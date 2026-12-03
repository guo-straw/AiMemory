<script setup lang="ts">
import { displayPath } from '../paths';
import { computed, nextTick, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { revealItemInDir } from '@tauri-apps/plugin-opener';
import {
  Check, CodeXml, Copy, FilePenLine, FileWarning, FolderOpen,
  Play, RefreshCw, Square, Terminal, X,
} from 'lucide-vue-next';
import {
  checkMcpRules, chooseProjectDirectory, mcpHttpStart,
  mcpHttpStatus, mcpHttpStop, mcpInfo, writeMcpRules,
} from '../api';
import type {
  ArchiveStatus, ClientSource, FolderRoot, McpHttpStatus, McpInfo, RuleResult, RuleScope,
} from '../types';
import AppSelect from './AppSelect.vue';

const props = defineProps<{
  workspaceRoot: string;
  archive?: ArchiveStatus | null;
  repositoryRoots?: FolderRoot[];
}>();

const emit = defineEmits<{ openArchive: [] }>();

const info = ref<McpInfo | null>(null);
const status = ref<McpHttpStatus | null>(null);
const loading = ref(false);
const changing = ref(false);
const error = ref('');
const copyState = ref('');
const addressField = ref<HTMLInputElement>();

const scope = ref<RuleScope>('user');
const projectPath = ref('');
const scopeOptions = [
  { value: 'user', label: '写入范围：用户级 · 全部项目' },
  { value: 'project', label: '写入范围：当前项目' },
];

type ClientRuleState = {
  checking: boolean;
  writing: boolean;
  failed: boolean;
  verifiedAfterManual: boolean;
  result: RuleResult | null;
  checkError: string;
};

const rules = reactive<Record<ClientSource, ClientRuleState>>({
  codex: { checking: false, writing: false, failed: false, verifiedAfterManual: false, result: null, checkError: '' },
  harness: { checking: false, writing: false, failed: false, verifiedAfterManual: false, result: null, checkError: '' },
});

const failureDrawerClient = ref<ClientSource | null>(null);
const drawerCopyState = ref('');
const drawerOpenError = ref('');
const drawerCloseButton = ref<HTMLButtonElement>();
const clientActionButtons: Partial<Record<ClientSource, HTMLButtonElement | null>> = {};
let drawerPrevFocus: HTMLElement | null = null;

function setDrawerCloseButton(el: unknown) {
  drawerCloseButton.value = el && typeof el === 'object' && 'focus' in el ? (el as HTMLButtonElement) : undefined;
}

function setClientActionButton(client: ClientSource, el: unknown) {
  if (el && typeof el === 'object' && 'focus' in el) {
    clientActionButtons[client] = el as HTMLButtonElement;
  }
}

const activeDrawerState = computed(() => (failureDrawerClient.value ? rules[failureDrawerClient.value] : null));
const clients: { key: ClientSource; name: string }[] = [
  { key: 'codex', name: 'Codex' },
  { key: 'harness', name: 'DeepSeek Harness' },
];

watch(() => props.repositoryRoots, roots => {
  if (!projectPath.value && roots?.length) {
    projectPath.value = roots[0].path;
  }
}, { immediate: true });

watch(() => props.workspaceRoot, () => {
  void refresh();
  if (isTauri()) void checkAllRules();
}, { immediate: true });

watch([scope, projectPath], () => {
  copyState.value = '';
  if (isTauri()) void checkAllRules();
});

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

async function refresh() {
  loading.value = true;
  error.value = '';
  try {
    status.value = await mcpHttpStatus();
    info.value = await mcpInfo();
  } catch (reason) {
    error.value = String(reason);
  } finally {
    loading.value = false;
  }
}

async function checkClientRule(client: ClientSource, manualVerify = false) {
  copyState.value = '';
  const state = rules[client];
  if (scope.value === 'project' && !projectPath.value.trim()) {
    state.result = null;
    state.checkError = '请先选择项目目录';
    return;
  }
  state.checking = true;
  state.checkError = '';
  try {
    const res = await checkMcpRules(client, scope.value, projectPath.value.trim());
    state.result = res;
    if (res.written) {
      if (manualVerify && state.failed) state.verifiedAfterManual = true;
      state.failed = false;
      if (manualVerify && failureDrawerClient.value === client) {
        failureDrawerClient.value = null;
        copyState.value = `${client === 'codex' ? 'Codex' : 'DeepSeek Harness'} 规则已手动写入并验证`;
      }
    }
  } catch (reason) {
    const message = String(reason);
    state.checkError = message;
    if (manualVerify && state.result) {
      state.result = { ...state.result, written: false, error: message };
    }
  } finally {
    state.checking = false;
  }
}

async function checkAllRules() {
  await Promise.all([checkClientRule('codex'), checkClientRule('harness')]);
}

async function writeClientRule(client: ClientSource) {
  copyState.value = '';
  const state = rules[client];
  if (scope.value === 'project' && !projectPath.value.trim()) {
    await pickProjectPath();
    if (!projectPath.value.trim()) return;
  }
  state.writing = true;
  state.checkError = '';
  try {
    const res = await writeMcpRules(client, scope.value, projectPath.value.trim());
    state.result = res;
    if (res.written) {
      state.failed = false;
      state.verifiedAfterManual = false;
      if (failureDrawerClient.value === client) failureDrawerClient.value = null;
      copyState.value = `${client === 'codex' ? 'Codex' : 'DeepSeek Harness'} 规则已写入`;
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

async function pickProjectPath() {
  try {
    const chosen = await chooseProjectDirectory();
    if (chosen) projectPath.value = chosen;
  } catch (reason) {
    error.value = String(reason);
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

function clientBadge(client: ClientSource) {
  const state = rules[client];
  if (state.failed) return { label: '写入失败', tone: 'warn' };
  if (state.verifiedAfterManual) return { label: '手动写入已验证', tone: 'ok' };
  if (state.result?.written) return { label: '已写入', tone: 'ok' };
  if (state.result?.error?.includes('更新')) return { label: '有更新', tone: 'warn' };
  return { label: '待写入', tone: 'muted' };
}

function clientWritebackSummary(client: ClientSource) {
  const turn = props.archive?.recentTurns.find(item => item.client === client && item.status === 'saved');
  const mcpText = status.value?.running ? 'MCP 服务运行中' : 'MCP 服务未启动';
  if (!turn) return `${mcpText} · 尚无写回记录`;
  const time = new Date(turn.completedAt).toLocaleString('zh-CN', { hour12: false });
  return `${mcpText} · 最近写回 ${time}`;
}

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

async function copy(text: string, field: HTMLInputElement | undefined, message: string, isDrawer = false) {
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
  if (event.key === 'Escape' && failureDrawerClient.value) {
    event.preventDefault();
    event.stopPropagation();
    failureDrawerClient.value = null;
  }
}

onMounted(() => document.addEventListener('keydown', onKeydown, true));
onBeforeUnmount(() => document.removeEventListener('keydown', onKeydown, true));
</script>

<template>
  <section class="settings-content-grid mcp-settings" data-testid="mcp-settings">
    <div class="mcp-page-heading">
      <header class="settings-section-title"><Terminal :size="18" /><h2>MCP 接入</h2></header>
    </div>

    <div class="settings-main-panel">
      <section class="mcp-http-panel" aria-labelledby="mcp-http-heading">
        <div class="mcp-http-heading">
          <div class="mcp-service-title">
            <h3 id="mcp-http-heading">MCP 服务</h3>
            <span class="mcp-status" :class="{ connected: status?.running }" role="status" data-testid="mcp-http-status">
              <i />{{ status?.running ? '运行中' : '未启动' }}
            </span>
          </div>
          <div class="mcp-service-actions">
            <button type="button" class="text-button" :disabled="loading || changing" @click="refresh">
              <RefreshCw :size="14" :class="{ spinning: loading }" />刷新状态
            </button>
            <button type="button" class="button" :class="{ primary: !status?.running }" :disabled="loading || changing || !status" @click="toggleService" data-testid="mcp-http-toggle">
              <Square v-if="status?.running" :size="13" /><Play v-else :size="13" />{{ changing ? (status?.running ? '正在停止…' : '正在启动…') : (status?.running ? '停止服务' : '启动服务') }}
            </button>
          </div>
        </div>

        <div class="mcp-address-field">
          <label class="field" for="mcp-http-url">本机连接</label>
          <div class="mcp-address-row">
            <input id="mcp-http-url" ref="addressField" :value="status?.url ?? ''" readonly spellcheck="false" aria-label="MCP HTTP 地址" data-testid="mcp-http-url" />
            <button type="button" class="button" :disabled="!status?.running || changing" @click="copy(status!.url, addressField, '地址已复制')" data-testid="copy-mcp-http-url">
              <Copy :size="14" />复制
            </button>
          </div>
        </div>
      </section>

      <section class="mcp-rules-section" aria-labelledby="mcp-rules-heading" data-testid="mcp-rules-section">
        <div class="mcp-rules-header">
          <h3 id="mcp-rules-heading">助手规则</h3>
          <AppSelect
            v-model="scope"
            :options="scopeOptions"
            aria-label="规则写入范围"
            data-testid="mcp-rule-scope"
          />
        </div>

        <div v-if="scope === 'project'" class="mcp-project-picker">
          <label class="field">项目目录
            <div class="mcp-project-row">
              <input v-model="projectPath" placeholder="选择或输入项目绝对路径" spellcheck="false" data-testid="mcp-rule-project-path" />
              <button type="button" class="button" data-testid="mcp-rule-pick-project" @click="pickProjectPath">
                <FolderOpen :size="14" />选择目录
              </button>
            </div>
          </label>
        </div>

        <div class="mcp-client-grid">
          <article
            v-for="client in clients"
            :key="client.key"
            class="mcp-client-card"
            :data-testid="`mcp-client-${client.key}`"
          >
            <header class="mcp-client-head">
              <span class="mcp-client-icon">
                <CodeXml v-if="client.key === 'codex'" :size="19" />
                <Terminal v-else :size="19" />
              </span>
              <h4>{{ client.name }}</h4>
              <span
                class="rule-badge"
                :class="clientBadge(client.key).tone"
                :data-testid="`mcp-rule-state-${client.key}`"
              >{{ clientBadge(client.key).label }}</span>
            </header>

            <div class="mcp-client-path">
              <span>目标规则文件</span>
              <code :data-testid="`mcp-rule-path-${client.key}`">
                {{ rules[client.key].result?.path ? displayPath(rules[client.key].result!.path) : (rules[client.key].checkError || '尚未检查') }}
              </code>
            </div>

            <p class="mcp-client-status" :class="{ active: status?.running }">
              <i />{{ clientWritebackSummary(client.key) }}
            </p>

            <div class="mcp-client-actions">
              <button
                v-if="rules[client.key].failed"
                :ref="el => setClientActionButton(client.key, el)"
                type="button"
                class="button primary"
                :data-testid="`mcp-manual-rule-${client.key}`"
                @click="failureDrawerClient = client.key"
              ><FilePenLine :size="14" />查看手动写入</button>
              <button
                v-else
                :ref="el => setClientActionButton(client.key, el)"
                type="button"
                class="button"
                :class="{ primary: !rules[client.key].result?.written }"
                :disabled="rules[client.key].writing || rules[client.key].checking"
                :data-testid="`mcp-write-rule-${client.key}`"
                @click="writeClientRule(client.key)"
              >
                <RefreshCw v-if="rules[client.key].writing || rules[client.key].result?.written" :size="14" :class="{ spinning: rules[client.key].writing }" />
                <FilePenLine v-else :size="14" />
                {{ rules[client.key].writing ? '写入中…' : rules[client.key].result?.written ? '更新规则' : '一键写入规则' }}
              </button>
              <button type="button" class="button" @click="emit('openArchive')">查看最近写回</button>
            </div>
          </article>
        </div>
      </section>

      <section class="mcp-fallback-rows" aria-label="写回与补归档策略">
        <h3>写回与补归档</h3>
        <div><span>助手优先整理</span><strong>已开启</strong></div>
        <div><span>未提交时补归档</span><strong class="accent">自动补归档</strong></div>
        <div><span>Codex CLI 不可用或失败</span><strong class="accent">自动 API 兜底</strong></div>
      </section>

      <p v-if="error || status?.error" class="inline-error" role="alert">{{ error || status?.error }}</p>
      <p class="mcp-copy-feedback" role="status" aria-live="polite">{{ copyState }}</p>
    </div>

    <aside class="settings-side-panel mcp-info-panel glass-surface">
      <h2>接入信息</h2>
      <dl class="mcp-paths">
        <div><dt>传输协议</dt><dd>Streamable HTTP</dd></div>
        <div><dt>服务范围</dt><dd>仅当前电脑 · 127.0.0.1</dd></div>
        <div><dt>启动方式</dt><dd>随知迹启动</dd></div>
        <template v-if="info">
          <div><dt>配置目录</dt><dd class="mcp-directory">{{ displayPath(info.dataDirectory) }}</dd></div>
          <div><dt>记忆库</dt><dd class="mcp-directory">{{ displayPath(info.vaultRoot) }}</dd></div>
        </template>
      </dl>
    </aside>

    <div v-if="failureDrawerClient && activeDrawerState?.result" class="rule-drawer-backdrop" @pointerdown.self="failureDrawerClient = null">
      <aside
        class="rule-drawer glass-raised"
        role="dialog"
        aria-modal="true"
        aria-labelledby="rule-failure-title"
        data-testid="mcp-rule-failure-drawer"
      >
        <header class="rule-drawer-head">
          <div class="rule-drawer-title">
            <FileWarning :size="22" aria-hidden="true" />
            <div>
              <h2 id="rule-failure-title">规则写入失败</h2>
              <span class="rule-client-pill">{{ failureDrawerClient === 'codex' ? 'Codex' : 'DeepSeek Harness' }}</span>
            </div>
          </div>
          <button :ref="setDrawerCloseButton" type="button" class="drawer-close-btn" aria-label="关闭抽屉" @click="failureDrawerClient = null">
            <X :size="16" />
          </button>
        </header>

        <div class="rule-error-banner" role="alert" data-testid="mcp-rule-error-reason">
          <strong>{{ activeDrawerState.result.error || '无法自动写入规则文件' }}</strong>
          <p>原有规则未改变，可手动粘贴托管区块并保存。</p>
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
          <p>复制下方托管规则区块，粘贴到目标文件末尾并保存。</p>
          <pre data-testid="mcp-rule-block">{{ activeDrawerState.result.rule }}</pre>
          <button
            type="button"
            class="button primary rule-copy-btn"
            data-testid="mcp-copy-rule-block"
            @click="copy(activeDrawerState.result.rule, undefined, '规则已复制，保存后请检查写入结果', true)"
          ><Copy :size="15" />复制规则</button>
          <p class="rule-manual-hint">保存后，在助手中新建会话以加载规则。</p>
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
.mcp-settings { column-gap: 28px; row-gap: 22px; }
.mcp-page-heading { grid-column: 1 / -1; }
.mcp-http-panel { padding: 20px; border: 1px solid var(--line); border-radius: 14px; background: var(--bg); }
.mcp-http-heading { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 16px; padding-bottom: 18px; border-bottom: 1px solid var(--line); }
.mcp-service-title { display: flex; align-items: center; gap: 12px; }
.mcp-service-title h3 { font-size: var(--font-size-section); font-weight: 600; }
.mcp-status {
  display: inline-flex; align-items: center; gap: 7px; padding: 3px 10px; border-radius: 999px;
  color: var(--muted); font-size: var(--font-size-label); background: var(--side); border: 1px solid var(--line);
}
.mcp-status i { width: 6px; height: 6px; flex-shrink: 0; border-radius: 50%; background: var(--faint); }
.mcp-status.connected {
  color: var(--success);
  background: color-mix(in srgb, var(--bg), var(--success) 10%);
  border-color: color-mix(in srgb, var(--line), var(--success) 35%);
}
.mcp-status.connected i { background: var(--success); }
.mcp-service-actions { display: flex; align-items: center; gap: 10px; }
.mcp-service-actions .text-button, .mcp-settings .button { font-size: var(--font-size-label); }
.mcp-address-field { display: grid; gap: 9px; margin-top: 18px; }
.mcp-address-row { display: flex; align-items: stretch; gap: 8px; }
.mcp-address-row input { flex: 1; width: 0; min-width: 0; padding: 10px 12px; border: 1px solid var(--line); border-radius: 10px; background: var(--side); color: var(--fg); font: 12.5px/1.6 Menlo, Consolas, monospace; }

.mcp-rules-section { margin-top: 26px; }
.mcp-rules-header { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; margin-bottom: 16px; }
.mcp-rules-header h3 { font-size: var(--font-size-section); font-weight: 600; }
.mcp-rules-header :deep(.app-select) { min-width: 240px; border-radius: 10px; }
.mcp-project-picker { margin-bottom: 16px; }
.mcp-project-row { display: flex; gap: 8px; }
.mcp-project-row input { flex: 1; min-width: 0; font-family: Menlo, Consolas, monospace; font-size: 12px; }
.mcp-client-grid { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px; }
.mcp-client-card {
  display: flex; flex-direction: column; gap: 14px; padding: 18px;
  border: 1px solid var(--line); border-radius: 16px; background: var(--side);
}
.mcp-client-head { display: flex; align-items: center; gap: 10px; }
.mcp-client-icon {
  width: 36px; height: 36px; border-radius: 10px; display: grid; place-items: center; flex-shrink: 0;
  background: var(--soft); border: 1px solid var(--accent-line); color: var(--accent-text);
}
.mcp-client-head h4 { font-size: 15.5px; font-weight: 600; margin: 0; }
.rule-badge {
  margin-left: auto; padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 550;
  border: 1px solid var(--line); background: var(--bg); color: var(--muted); white-space: nowrap;
}
.rule-badge.ok {
  background: color-mix(in srgb, var(--bg), var(--success) 10%);
  border-color: color-mix(in srgb, var(--line), var(--success) 35%);
  color: var(--success);
}
.rule-badge.warn {
  background: var(--warning-soft);
  border-color: var(--warning-line);
  color: var(--warning);
}
.mcp-client-path { display: grid; gap: 4px; }
.mcp-client-path span { font-size: 12px; color: var(--muted); }
.mcp-client-path code { font: 12px/1.55 Menlo, Consolas, monospace; color: var(--fg); overflow-wrap: anywhere; }
.mcp-client-status { display: flex; align-items: center; gap: 8px; font-size: 12px; color: var(--muted); }
.mcp-client-status i { width: 7px; height: 7px; border-radius: 50%; background: var(--faint); flex-shrink: 0; }
.mcp-client-status.active i { background: var(--success); }
.mcp-client-actions { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-top: auto; }

.mcp-fallback-rows { margin-top: 26px; padding-top: 20px; border-top: 1px solid var(--line); }
.mcp-fallback-rows h3 { font-size: var(--font-size-section); font-weight: 600; margin-bottom: 12px; }
.mcp-fallback-rows > div {
  display: flex; align-items: center; justify-content: space-between; gap: 12px;
  padding: 13px 0; border-bottom: 1px solid var(--line); font-size: 13px;
}
.mcp-fallback-rows > div span { color: var(--muted); }
.mcp-fallback-rows > div strong { font-weight: 550; }
.mcp-fallback-rows > div strong.accent { color: var(--accent-text); }

.mcp-copy-feedback { min-height: 18px; margin-top: 10px; color: var(--accent-text); font-size: var(--font-size-label); line-height: 1.5; }
.mcp-info-panel .mcp-paths { gap: 16px; }
.mcp-info-panel .mcp-paths dd { font: inherit; color: var(--fg); }
.mcp-info-panel .mcp-paths .mcp-directory { font: 11px/1.8 Menlo, Consolas, monospace; }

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
.rule-error-banner strong { display: block; font-size: 13.5px; margin-bottom: 4px; }
.rule-error-banner p { font-size: 12.5px; }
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

@media (max-width: 820px) {
  .mcp-client-grid { grid-template-columns: 1fr; }
}
@media (max-width: 700px) {
  .mcp-http-panel { padding: 18px; }
}
@media (max-width: 480px) {
  .mcp-service-actions { width: 100%; justify-content: space-between; }
  .mcp-address-row { flex-direction: column; }
  .mcp-address-row input { width: 100%; flex: auto; }
}
</style>
