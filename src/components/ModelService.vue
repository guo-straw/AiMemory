<script setup lang="ts">
import { computed, reactive, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { openUrl } from '@tauri-apps/plugin-opener';
import {
  ArrowUpRight, Braces, Check, CircleAlert, CircleCheck, Eye, EyeOff,
  FolderOpen, Layers2, MessagesSquare, PlugZap, RefreshCw, Scan, Terminal, UserRoundCheck,
} from 'lucide-vue-next';
import {
  apiModels, apiTest, chooseCodexCliFile, codexCliInspect,
  codexCliModels, codexCliScan, codexCliTest,
} from '../api';
import { createServiceDraft, modelPresets, normalizedEndpoint, providers, serviceInput } from '../model-services';
import type { ServiceDraft, ServiceKind } from '../model-services';
import type { ChatBackend, CodexCliInfo, ConnectionTest, ServiceConfig, ServiceProvider } from '../types';
import AppSelect from './AppSelect.vue';
import ModelCombobox from './ModelCombobox.vue';
import type { ModelOption } from './ModelCombobox.vue';
import openaiMark from '../assets/providers/openai.svg';
import deepseekMark from '../assets/providers/deepseek.svg';
import aihubmixMark from '../assets/providers/aihubmix.svg';

const props = defineProps<{
  kind: ServiceKind;
  saved: ServiceConfig;
  disabled: boolean;
  chatBackend?: ChatBackend;
  codexCliPath?: string;
  codexCliModel?: string;
}>();

const emit = defineEmits<{
  openGuide: [provider: ServiceProvider];
  'update:chatBackend': [value: ChatBackend];
  'update:codexCliPath': [value: string];
  'update:codexCliModel': [value: string];
}>();

const draft = defineModel<ServiceDraft>({ required: true });
const showKey = ref(false);

const tests = reactive({ running: false, result: null as ConnectionTest | null, error: '' });
const models = reactive({ running: false, ids: [] as string[], loaded: false, error: '', manual: false });
const cli = reactive({
  scanning: false,
  scanned: false,
  candidates: [] as CodexCliInfo[],
  info: null as CodexCliInfo | null,
  inspectError: '',
  modelsRunning: false,
  modelsLoaded: false,
  modelIds: [] as string[],
  modelsError: '',
  manualModel: false,
  testing: false,
  testResult: '',
  testUsageText: '',
  testError: '',
});

let testVersion = 0;
let modelsVersion = 0;
let cliVersion = 0;
let cliModelsVersion = 0;
let cliTestVersion = 0;
let cached: Partial<Record<ServiceProvider, ServiceDraft>> = {};

const isChat = computed(() => props.kind === 'chat');
const backend = computed<ChatBackend>(() => (isChat.value ? (props.chatBackend ?? 'api') : 'api'));
const providerOptions = computed(() => providers.filter(item => isChat.value || item.value !== 'deepseek'));
const savedKey = computed(() => props.saved.hasApiKey && normalizedEndpoint(draft.value.baseUrl) === normalizedEndpoint(props.saved.baseUrl));
const backupProviderLabel = computed(() => providers.find(item => item.value === draft.value.provider)?.label ?? '自定义');
const backupConfigured = computed(() => !draft.value.clearKey && !!draft.value.baseUrl.trim() && !!draft.value.model.trim() && (savedKey.value || !!draft.value.apiKey.trim()));

const modelOptions = computed<ModelOption[]>(() => {
  const preset = modelPresets[props.kind][draft.value.provider] ?? [];
  const badge = isChat.value ? '聊天' : '向量';
  const map = new Map<string, ModelOption>();
  if (models.ids.length) {
    for (const id of models.ids) {
      map.set(id, { value: id, label: id, badge });
    }
  } else {
    for (const item of preset) {
      map.set(item.value, { value: item.value, label: item.label, badge });
    }
  }
  if (draft.value.model && !map.has(draft.value.model)) {
    return [{ value: draft.value.model, label: draft.value.model, badge }, ...map.values()];
  }
  return [...map.values()];
});

const cliPathOptions = computed(() => {
  const items = cli.candidates.map(item => ({
    value: item.path,
    label: item.path,
  }));
  const current = props.codexCliPath?.trim();
  if (current && !items.some(item => item.value === current)) {
    items.unshift({ value: current, label: current });
  }
  if (!items.length) {
    return [{ value: '', label: '未检测到独立安装' }];
  }
  return items;
});

const cliModelOptions = computed<ModelOption[]>(() => {
  const options: ModelOption[] = [{ value: '', label: '跟随 CLI 配置', badge: '默认' }];
  for (const id of cli.modelIds) {
    options.push({ value: id, label: id, badge: 'CLI' });
  }
  const current = props.codexCliModel?.trim();
  if (current && !options.some(item => item.value === current)) {
    options.push({ value: current, label: current, badge: '自定义' });
  }
  return options;
});

const cliReady = computed(() => !!props.codexCliPath?.trim() && !!cli.info && !cli.inspectError);
const cliLoggedIn = computed(() => {
  if (!cli.info) return false;
  const status = cli.info.loginStatus.trim();
  if (!status) return false;
  return !/not logged|logged out|login required|unauthenticated|未登录/i.test(status);
});

function resetModelCatalog(resetManual = false) {
  modelsVersion++;
  models.running = false;
  models.ids = [];
  models.loaded = false;
  models.error = '';
  if (resetManual) models.manual = false;
}

watch(() => props.saved, () => { cached = {}; });
watch(() => [draft.value.provider, draft.value.baseUrl, draft.value.model, draft.value.apiKey, draft.value.clearKey], () => {
  testVersion++;
  tests.running = false;
  tests.result = null;
  tests.error = '';
}, { flush: 'sync' });
watch(() => [draft.value.provider, normalizedEndpoint(draft.value.baseUrl)], () => {
  resetModelCatalog(true);
}, { flush: 'sync' });
watch(() => [draft.value.apiKey, draft.value.clearKey], () => {
  resetModelCatalog(false);
}, { flush: 'sync' });

watch(backend, value => {
  if (value === 'codexCli' && isTauri()) {
    if (props.codexCliPath?.trim()) {
      void inspectCli(props.codexCliPath.trim());
    } else if (!cli.scanned) {
      void scanCli();
    }
  }
}, { immediate: true });

watch(() => [props.codexCliPath, props.codexCliModel], () => {
  cliTestVersion++;
  cli.testResult = '';
  cli.testUsageText = '';
  cli.testError = '';
}, { flush: 'sync' });

function chooseProvider(provider: string) {
  const selected = provider as ServiceProvider;
  if (selected === draft.value.provider) return;
  cached[draft.value.provider] = { ...draft.value };
  draft.value = cached[selected] ?? createServiceDraft(props.kind, undefined, selected);
}

function switchBackend(next: ChatBackend) {
  if (props.disabled) return;
  emit('update:chatBackend', next);
}

async function fetchModels() {
  if (models.running) return;
  const version = ++modelsVersion;
  models.running = true;
  models.error = '';
  try {
    const input = serviceInput(draft.value, props.saved);
    const ids = await apiModels(props.kind, input.baseUrl, input.apiKey);
    if (version !== modelsVersion) return;
    models.ids = ids;
    models.loaded = true;
  } catch (error) {
    if (version === modelsVersion) models.error = String(error);
  } finally {
    if (version === modelsVersion) models.running = false;
  }
}

async function testService() {
  if (tests.running) return;
  const version = ++testVersion;
  tests.running = true;
  tests.error = '';
  tests.result = null;
  try {
    const result = await apiTest(props.kind, serviceInput(draft.value, props.saved));
    if (version === testVersion) tests.result = result;
  } catch (error) {
    if (version === testVersion) tests.error = String(error);
  } finally {
    if (version === testVersion) tests.running = false;
  }
}

async function scanCli() {
  if (cli.scanning) return;
  const version = ++cliVersion;
  cli.scanning = true;
  cli.inspectError = '';
  try {
    const found = await codexCliScan();
    if (version !== cliVersion) return;
    cli.candidates = found;
    cli.scanned = true;
    const current = props.codexCliPath?.trim();
    const matched = current ? found.find(item => item.path === current) : undefined;
    if (matched) {
      cli.info = matched;
    } else if (!current && found.length) {
      emit('update:codexCliPath', found[0].path);
      cli.info = found[0];
    } else if (current) {
      await inspectCli(current);
    } else {
      cli.info = null;
    }
  } catch (error) {
    if (version === cliVersion) cli.inspectError = String(error);
  } finally {
    if (version === cliVersion) cli.scanning = false;
  }
}

async function inspectCli(path: string) {
  const target = path.trim();
  if (!target) {
    cli.info = null;
    cli.inspectError = '';
    return;
  }
  const version = ++cliVersion;
  cli.scanning = true;
  cli.inspectError = '';
  try {
    const info = await codexCliInspect(target);
    if (version !== cliVersion) return;
    cli.info = info;
    if (!cli.candidates.some(item => item.path === info.path)) {
      cli.candidates = [info, ...cli.candidates];
    }
    if (info.path !== props.codexCliPath) {
      emit('update:codexCliPath', info.path);
    }
  } catch (error) {
    if (version === cliVersion) {
      cli.info = null;
      cli.inspectError = String(error);
    }
  } finally {
    if (version === cliVersion) cli.scanning = false;
  }
}

async function pickCliFile() {
  try {
    const selected = await chooseCodexCliFile();
    if (!selected) return;
    emit('update:codexCliPath', selected);
    await inspectCli(selected);
  } catch (error) {
    cli.inspectError = String(error);
  }
}

function chooseCliCandidate(path: string) {
  if (!path) return;
  emit('update:codexCliPath', path);
  void inspectCli(path);
}

async function fetchCliModels() {
  const path = props.codexCliPath?.trim();
  if (!path || cli.modelsRunning) return;
  const version = ++cliModelsVersion;
  cli.modelsRunning = true;
  cli.modelsError = '';
  try {
    const ids = await codexCliModels(path);
    if (version !== cliModelsVersion) return;
    cli.modelIds = ids;
    cli.modelsLoaded = true;
  } catch (error) {
    if (version === cliModelsVersion) cli.modelsError = String(error);
  } finally {
    if (version === cliModelsVersion) cli.modelsRunning = false;
  }
}

async function testCliArchive() {
  const path = props.codexCliPath?.trim();
  if (!path || cli.testing) return;
  const version = ++cliTestVersion;
  cli.testing = true;
  cli.testResult = '';
  cli.testUsageText = '';
  cli.testError = '';
  try {
    const res = await codexCliTest(path, props.codexCliModel ?? '');
    if (version !== cliTestVersion) return;
    cli.testResult = res;
    cli.testUsageText = '用量请查看归档统计';
  } catch (error) {
    if (version === cliTestVersion) cli.testError = String(error);
  } finally {
    if (version === cliTestVersion) cli.testing = false;
  }
}

function openCliGuide() {
  void openUrl('https://learn.chatgpt.com/docs/codex/cli').catch(error => {
    cli.inspectError = String(error);
  });
}
</script>

<template>
  <section class="model-service" :class="{ 'vector-service glass-surface': !isChat }" :data-testid="`${kind}-service`">
    <header class="model-service-heading">
      <div class="model-service-title">
        <MessagesSquare v-if="isChat" :size="18" /><Layers2 v-else :size="18" />
        <h2>{{ isChat ? '聊天模型' : '向量模型' }}</h2>
      </div>
      <div v-if="isChat" class="backend-switch" role="group" aria-label="聊天执行方式">
        <button
          type="button"
          :class="{ active: backend === 'api' }"
          :aria-pressed="backend === 'api'"
          :disabled="disabled"
          data-testid="chat-backend-api"
          @click="switchBackend('api')"
        >API</button>
        <button
          type="button"
          :class="{ active: backend === 'codexCli' }"
          :aria-pressed="backend === 'codexCli'"
          :disabled="disabled"
          data-testid="chat-backend-codexCli"
          @click="switchBackend('codexCli')"
        ><Terminal :size="14" aria-hidden="true" />Codex CLI</button>
      </div>
    </header>

    <fieldset v-if="backend === 'api'" :disabled="disabled" :class="{ 'custom-fields': draft.provider === 'custom' }">
      <legend class="sr-only">{{ isChat ? '聊天模型配置' : '向量模型配置' }}</legend>
      <div class="provider-field">
        <span :id="`${kind}-provider-label`" class="model-field-label">服务提供商</span>
        <div v-if="isChat" class="provider-choices" role="group" :aria-labelledby="`${kind}-provider-label`">
          <button
            v-for="provider in providerOptions"
            :key="provider.value"
            type="button"
            class="provider-choice"
            :class="{ selected: draft.provider === provider.value }"
            :aria-pressed="draft.provider === provider.value"
            :title="provider.description"
            :data-testid="`${kind}-provider-${provider.value}`"
            @click="chooseProvider(provider.value)"
          >
            <span class="provider-choice-title">
              <Braces v-if="provider.value === 'custom'" :size="17" />
              <img
                v-else
                :src="provider.value === 'openai' ? openaiMark : provider.value === 'aihubmix' ? aihubmixMark : deepseekMark"
                :class="{ 'openai-provider-mark': provider.value === 'openai' }"
                alt=""
                width="17"
                height="17"
              />
              <strong>{{ provider.label }}</strong>
              <Check v-if="draft.provider === provider.value" :size="14" class="provider-check" aria-hidden="true" />
            </span>
          </button>
        </div>
        <AppSelect
          v-else
          :model-value="draft.provider"
          :options="providerOptions"
          :disabled="disabled"
          aria-label="向量服务提供商"
          data-testid="embedding-provider"
          @update:model-value="chooseProvider"
        />
      </div>

      <label v-if="draft.provider === 'custom'" class="field base-field">服务地址
        <input v-model="draft.baseUrl" type="url" required placeholder="https://llm.example.com/v1" spellcheck="false" :data-testid="`${kind}-base-url`" />
      </label>

      <div class="service-key">
        <div class="model-label-row">
          <label :for="`${kind}-api-key-input`" class="field-inline-label">API Key</label>
          <button
            type="button"
            class="text-button guide-trigger"
            :data-testid="`${kind}-key-guide`"
            @click="emit('openGuide', draft.provider)"
          >获取 API Key <ArrowUpRight :size="13" aria-hidden="true" /></button>
        </div>
        <span class="password-field">
          <input
            :id="`${kind}-api-key-input`"
            v-model="draft.apiKey"
            :type="showKey ? 'text' : 'password'"
            autocomplete="new-password"
            spellcheck="false"
            :disabled="draft.clearKey"
            :placeholder="savedKey && !draft.clearKey ? '••••••••••••••••' : '输入 API Key'"
            :data-testid="`${kind}-api-key`"
          />
          <button
            type="button"
            class="key-visibility-btn"
            :aria-label="showKey ? '隐藏 API Key' : '显示 API Key'"
            :disabled="draft.clearKey"
            @click="showKey = !showKey"
          >
            <Eye v-if="showKey" :size="16" aria-hidden="true" />
            <EyeOff v-else :size="16" aria-hidden="true" />
          </button>
        </span>
        <small class="model-hint">
          {{ savedKey && !draft.clearKey ? 'API Key 已保存（密钥加密保存在此设备）' : '密钥加密保存在此设备。' }}
        </small>
        <label v-if="savedKey" class="clear-key">
          <input v-model="draft.clearKey" type="checkbox" :data-testid="`${kind}-clear-key`" />移除已存密钥
        </label>
      </div>

      <div class="field model-field">
        <div class="model-label-row">
          <label :id="`${kind}-model-label`">模型</label>
          <button
            type="button"
            class="text-button"
            :disabled="models.running || !draft.baseUrl.trim() || disabled"
            :data-testid="`${kind}-fetch-models`"
            @click="fetchModels"
          >
            <RefreshCw :size="13" :class="{ spinning: models.running }" />{{ models.running ? '正在刷新…' : '刷新模型' }}
          </button>
        </div>

        <template v-if="!models.manual">
          <ModelCombobox
            :model-value="draft.model"
            :options="modelOptions"
            :disabled="disabled"
            :aria-labelledby="`${kind}-model-label`"
            :aria-label="isChat ? '聊天模型' : '向量模型'"
            :data-testid="`${kind}-model`"
            @update:model-value="draft.model = $event"
          />
        </template>
        <label v-else class="manual-model">模型 ID
          <input v-model="draft.model" required placeholder="输入服务支持的模型 ID" spellcheck="false" :data-testid="`${kind}-manual-model`" />
        </label>

        <div class="model-status-row">
          <span v-if="models.running" class="model-status-text" role="status">正在加载模型列表…</span>
          <span v-else-if="models.error" class="model-status-error" role="alert" :data-testid="`${kind}-models-error`">
            {{ models.error }}（保留当前选项）
          </span>
          <span v-else-if="models.loaded && !models.ids.length" class="model-status-text" role="status">
            列表为空，可手动输入模型 ID
          </span>
          <span v-else-if="models.loaded" class="model-status-text" role="status">
            列表已更新（{{ models.ids.length }} 个）
          </span>
          <span v-else class="model-status-text muted">
            {{ modelOptions.length ? '内置预设 · 可刷新最新列表' : '可刷新或手动输入模型 ID' }}
          </span>
          <button
            type="button"
            class="text-button manual-toggle"
            :data-testid="`${kind}-toggle-manual-model`"
            @click="models.manual = !models.manual"
          >{{ models.manual ? '从列表选择' : '手动输入模型 ID' }}</button>
        </div>
      </div>

      <footer class="model-service-footer">
        <button
          type="button"
          class="button"
          :disabled="tests.running || disabled || !draft.model.trim()"
          :data-testid="`test-${kind}`"
          @click="testService"
        >
          <RefreshCw v-if="tests.running" :size="15" class="spinning" /><PlugZap v-else :size="16" />
          {{ tests.running ? '正在测试…' : '测试所选模型' }}
        </button>
        <span v-if="tests.result" class="test-pass-pill" role="status" :data-testid="`${kind}-test-result`">
          <Check :size="13" aria-hidden="true" />
          {{ isChat ? '已通过归档格式测试' : '已通过向量连接测试' }}
        </span>
        <span v-else-if="!tests.error && !tests.running" class="model-hint inline-hint">尚未测试</span>
      </footer>
      <p v-if="tests.result" class="connection-usage" :data-testid="`${kind}-test-usage`">
        {{ tests.result.usageReported ? `本次测试 ${tests.result.inputTokens + tests.result.outputTokens} tokens · ${tests.result.latencyMs} ms` : `未返回用量 · ${tests.result.latencyMs} ms` }}
      </p>
      <p v-if="tests.error" class="inline-error" role="alert" :data-testid="`${kind}-test-error`">{{ tests.error }}</p>
    </fieldset>

    <fieldset v-else :disabled="disabled" class="codex-cli-fields" data-testid="codex-cli-panel">
      <legend class="sr-only">Codex CLI 配置</legend>
      <div class="field">
        <label id="cli-path-label">CLI 程序</label>
        <AppSelect
          :model-value="codexCliPath ?? ''"
          :options="cliPathOptions"
          :disabled="disabled || cli.scanning || !cliPathOptions[0].value"
          aria-labelledby="cli-path-label"
          data-testid="codex-cli-path-select"
          @update:model-value="chooseCliCandidate"
        />
        <div class="cli-action-row">
          <button type="button" class="button" :disabled="cli.scanning || disabled" data-testid="codex-cli-scan" @click="scanCli">
            <Scan :size="15" :class="{ spinning: cli.scanning }" />{{ cli.scanning ? '扫描中…' : '重新扫描' }}
          </button>
          <button type="button" class="button" :disabled="cli.scanning || disabled" data-testid="codex-cli-pick" @click="pickCliFile">
            <FolderOpen :size="15" />选择文件
          </button>
          <button type="button" class="text-button cli-install-link" @click="openCliGuide">
            安装指南 <ArrowUpRight :size="13" aria-hidden="true" />
          </button>
        </div>
      </div>

      <div
        class="cli-status-banner"
        :class="{ ok: cliReady && cliLoggedIn, warn: !cliReady || !cliLoggedIn }"
        role="status"
        data-testid="codex-cli-status"
      >
        <CircleCheck v-if="cliReady && cliLoggedIn" :size="18" aria-hidden="true" />
        <CircleAlert v-else :size="18" aria-hidden="true" />
        <div>
          <template v-if="cli.scanning">
            <strong>正在检查独立 Codex CLI</strong>
            <p>仅检查独立安装程序，不借用桌面客户端内置 CLI。</p>
          </template>
          <template v-else-if="cli.inspectError">
            <strong>CLI 不可用</strong>
            <p>{{ cli.inspectError }}</p>
          </template>
          <template v-else-if="!cliReady">
            <strong>未检测到独立 Codex CLI</strong>
            <p>安装后重新扫描，或手动选择程序。</p>
          </template>
          <template v-else-if="!cliLoggedIn">
            <strong>未登录</strong>
            <p>{{ cli.info?.loginStatus || '请先在终端登录 Codex CLI' }} · {{ cli.info?.version }}</p>
          </template>
          <template v-else>
            <strong>已登录</strong>
            <p>{{ cli.info?.loginStatus }} · {{ cli.info?.version }}</p>
          </template>
        </div>
      </div>

      <div class="field model-field">
        <div class="model-label-row">
          <label id="cli-model-label">模型</label>
          <button
            v-if="cliReady"
            type="button"
            class="text-button"
            :disabled="cli.modelsRunning || disabled"
            data-testid="codex-cli-fetch-models"
            @click="fetchCliModels"
          >
            <RefreshCw :size="13" :class="{ spinning: cli.modelsRunning }" />{{ cli.modelsRunning ? '正在刷新…' : '刷新模型' }}
          </button>
        </div>
        <template v-if="!cli.manualModel">
          <ModelCombobox
            :model-value="codexCliModel ?? ''"
            :options="cliModelOptions"
            :disabled="disabled || !cliReady"
            placeholder="等待 CLI 就绪"
            aria-labelledby="cli-model-label"
            data-testid="codex-cli-model"
            @update:model-value="emit('update:codexCliModel', $event)"
          />
        </template>
        <label v-else class="manual-model">模型 ID
          <input
            :value="codexCliModel ?? ''"
            placeholder="留空表示跟随 CLI 配置"
            spellcheck="false"
            data-testid="codex-cli-manual-model"
            @input="emit('update:codexCliModel', ($event.target as HTMLInputElement).value)"
          />
        </label>
        <div v-if="cliReady" class="model-status-row">
          <span v-if="cli.modelsError" class="model-status-error" role="alert">{{ cli.modelsError }}（保留已选项）</span>
          <span v-else-if="cli.modelsLoaded" class="model-status-text" role="status">
            {{ cli.modelIds.length ? `已加载 ${cli.modelIds.length} 个 CLI 模型` : 'CLI 未返回模型列表，可跟随默认配置或手填' }}
          </span>
          <button
            type="button"
            class="text-button manual-toggle"
            @click="cli.manualModel = !cli.manualModel"
          >{{ cli.manualModel ? '从列表选择' : '手动指定模型 ID' }}</button>
        </div>
      </div>

      <div class="cli-backup-section">
        <div class="cli-backup-head">
          <h3>API 兜底</h3>
          <span class="backup-pill" :class="{ active: backupConfigured }">{{ backupConfigured ? '已开启' : '未配置' }}</span>
        </div>
        <div class="cli-backup-card">
          <span>{{ backupProviderLabel }} · {{ draft.model || '未选择模型' }}</span>
          <button type="button" class="button" data-testid="configure-backup-api" @click="switchBackend('api')">配置备用 API</button>
        </div>
      </div>

      <footer class="model-service-footer cli-footer">
        <template v-if="!cliReady">
          <span class="cli-fallback-note" data-testid="codex-cli-fallback-note"><i />{{ backupConfigured ? 'CLI 不可用时可使用备用 API' : '未配置备用 API，暂无法自动兜底' }}</span>
          <button type="button" class="button" data-testid="switch-back-to-api" @click="switchBackend('api')">切换回 API 模式</button>
        </template>
        <template v-else>
          <span v-if="cli.testResult" class="test-pass-pill" role="status" data-testid="codex-cli-test-result">
            <Check :size="13" />{{ cli.testResult }}
          </span>
          <span v-else-if="!cli.testError" class="model-hint inline-hint">{{ cli.testing ? '正在测试归档…' : '尚未测试归档' }}</span>
          <div class="cli-footer-actions">
            <button type="button" class="button" :disabled="cli.scanning || disabled" data-testid="codex-cli-check-login" @click="inspectCli(codexCliPath ?? '')">
              <UserRoundCheck :size="15" />检查登录
            </button>
            <button type="button" class="button" :disabled="cli.testing || !cliLoggedIn || disabled" data-testid="codex-cli-test" @click="testCliArchive">
              <RefreshCw v-if="cli.testing" :size="15" class="spinning" /><PlugZap v-else :size="15" />
              {{ cli.testing ? '测试中…' : '测试归档' }}
            </button>
          </div>
        </template>
      </footer>
      <p v-if="cli.testUsageText" class="connection-usage" data-testid="codex-cli-test-usage">{{ cli.testUsageText }}</p>
      <p v-if="cli.testError" class="inline-error" role="alert" data-testid="codex-cli-test-error">{{ cli.testError }}</p>
    </fieldset>
  </section>
</template>

<style scoped>
.model-service { min-width: 0; }
.model-service-heading { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; min-height: 40px; }
.model-service-title { display: flex; align-items: center; gap: 10px; }
.model-service-title > svg { flex-shrink: 0; color: var(--accent-text); }
.model-service-title h2 { font-size: var(--font-size-section); font-weight: 600; }
.backend-switch {
  display: inline-flex;
  align-items: center;
  padding: 4px;
  gap: 4px;
  border-radius: 12px;
  background: var(--side);
  border: 1px solid var(--line);
}
.backend-switch button {
  display: inline-flex;
  align-items: center;
  gap: 6px;
  min-height: 32px;
  padding: 5px 14px;
  border: 0;
  border-radius: 9px;
  background: transparent;
  color: var(--muted);
  font-size: var(--font-size-body);
  font-weight: 500;
}
.backend-switch button.active {
  background: var(--accent);
  color: #fff;
  font-weight: 600;
}
.model-service fieldset { min-width: 0; padding: 0; margin: 20px 0 0; border: 0; }
.sr-only { position: absolute; width: 1px; height: 1px; padding: 0; overflow: hidden; clip-path: inset(50%); white-space: nowrap; }
.model-field-label, .model-service .field, .field-inline-label { color: var(--fg); font-size: var(--font-size-label); font-weight: 550; }
.model-field-label { display: block; margin-bottom: 8px; }
.provider-choices { display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 8px; }
.provider-choice { min-width: 0; min-height: 40px; padding: 8px 10px; text-align: left; border: 1px solid var(--line); border-radius: 10px; background: var(--bg); }
.provider-choice:hover { border-color: var(--accent-line); background: var(--soft); }
.provider-choice.selected { border-color: var(--accent); background: var(--soft); }
.provider-choice-title { display: flex; align-items: center; gap: 7px; }
.provider-choice-title strong { font-size: var(--font-size-body); font-weight: 550; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.provider-choice-title > img, .provider-choice-title > svg { flex-shrink: 0; }
:global(html[style*="color-scheme: dark"] .openai-provider-mark) { filter: invert(1); }
.provider-choice-title > svg { color: var(--muted); }
.provider-check { margin-left: auto; color: var(--accent-text) !important; }
.model-service .field, .service-key { margin-top: 18px; }
.model-service .field { display: flex; flex-direction: column; gap: 8px; }
.model-label-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; min-height: 20px; }
.model-label-row .text-button { padding: 2px 4px; font-size: var(--font-size-label); color: var(--accent-text); }
.model-service :deep(.app-select) { width: 100%; min-height: 38px; height: 38px; padding: 7px 12px; font-size: var(--font-size-body); font-weight: 400; border-radius: 10px; }
.model-service .field input, .service-key input { height: 38px; border: 1px solid var(--line); border-radius: 10px; padding: 7px 12px; background: var(--bg); color: var(--fg); font-size: var(--font-size-body); font-weight: 400; width: 100%; }
.service-key { min-width: 0; display: grid; gap: 8px; }
.model-service input[type=url], .manual-model input { font-family: Menlo, Consolas, monospace; font-size: 12px; }
.password-field { display: flex; align-items: center; position: relative; }
.password-field input { padding-right: 40px !important; }
.key-visibility-btn {
  position: absolute; right: 6px; width: 30px; height: 30px; border: 0; border-radius: 7px;
  background: transparent; color: var(--muted); display: grid; place-items: center;
}
.key-visibility-btn:hover:not(:disabled) { color: var(--fg); background: var(--side); }
.model-service .clear-key { margin-top: 2px; }
.manual-model { display: grid; gap: 8px; font-size: var(--font-size-label); font-weight: 400; color: var(--muted); margin-top: 2px; }
.model-hint { font-size: 11.5px; line-height: 1.5; font-weight: 400; color: var(--muted); }
.inline-hint { margin: 0; }
.model-status-row { display: flex; align-items: center; justify-content: space-between; gap: 10px; flex-wrap: wrap; min-height: 22px; }
.model-status-text { font-size: 12px; color: var(--muted); }
.model-status-error { font-size: 12px; color: var(--danger); overflow-wrap: anywhere; }
.manual-toggle { padding: 2px 4px; font-size: 12px; color: var(--accent-text); margin-left: auto; }
.model-service-footer { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 12px; border-top: 1px solid var(--line); margin-top: 20px; padding-top: 16px; }
.test-pass-pill {
  display: inline-flex; align-items: center; gap: 6px; padding: 4px 11px; border-radius: 999px;
  background: color-mix(in srgb, var(--bg), var(--success) 12%);
  border: 1px solid color-mix(in srgb, var(--line), var(--success) 35%);
  color: var(--success); font-size: 12px; font-weight: 550;
}
.vector-service { border-radius: var(--radius-panel); padding: 24px; }
.cli-action-row { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; margin-top: 2px; }
.cli-install-link { margin-left: auto; color: var(--accent-text); font-size: 12px; padding: 4px 6px; }
.cli-status-banner {
  display: flex; align-items: flex-start; gap: 12px; padding: 14px 16px; margin-top: 16px;
  border-radius: 12px; border: 1px solid var(--line); background: var(--side);
}
.cli-status-banner.ok {
  background: color-mix(in srgb, var(--bg), var(--success) 9%);
  border-color: color-mix(in srgb, var(--line), var(--success) 35%);
  color: var(--success);
}
.cli-status-banner.warn {
  background: var(--warning-soft);
  border-color: var(--warning-line);
  color: var(--warning);
}
.cli-status-banner > svg { flex-shrink: 0; margin-top: 2px; }
.cli-status-banner strong { display: block; font-size: 13.5px; font-weight: 600; margin-bottom: 3px; }
.cli-status-banner p { font-size: 12px; line-height: 1.5; opacity: 0.92; overflow-wrap: anywhere; }
.cli-backup-section { margin-top: 20px; padding-top: 18px; border-top: 1px solid var(--line); }
.cli-backup-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; }
.cli-backup-head h3 { font-size: 15px; font-weight: 600; }
.backup-pill {
  padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 550;
  background: var(--side); border: 1px solid var(--line); color: var(--muted);
}
.backup-pill.active {
  background: color-mix(in srgb, var(--bg), var(--success) 12%);
  border-color: color-mix(in srgb, var(--line), var(--success) 35%);
  color: var(--success);
}
.cli-backup-card {
  display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap;
  padding: 10px 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--side);
}
.cli-backup-card > span { font-size: 13.5px; font-weight: 500; }
.cli-fallback-note { display: inline-flex; align-items: center; gap: 8px; color: var(--warning); font-size: 13px; font-weight: 550; }
.cli-fallback-note i { width: 8px; height: 8px; border-radius: 50%; background: var(--warning); }
.cli-footer-actions { display: flex; align-items: center; gap: 10px; margin-left: auto; }
@media (max-width: 1180px) and (min-width: 701px) {
  .provider-choices { grid-template-columns: repeat(2, minmax(0, 1fr)); }
}
@media (max-width: 700px) {
  .provider-choices { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 6px; }
  .vector-service { padding: 18px; }
}
</style>
