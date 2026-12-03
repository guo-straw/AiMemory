<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { Check, Copy, NotebookTabs, RefreshCw } from 'lucide-vue-next';
import { topicContext } from '../api';
import type { CompactContext, Repository, Topic } from '../types';
import AppSelect from './AppSelect.vue';

const props = defineProps<{
  repositoryId: string | null;
  repositories: Repository[];
  topics: Topic[];
}>();

const emit = defineEmits<{ openTopic: [id: string] }>();

const selectedRepoId = ref(props.repositoryId ?? props.repositories[0]?.id ?? '');
const taskQuery = ref('');
const budgetTokens = ref('1200');
const loading = ref(false);
const error = ref('');
const contextResult = ref<CompactContext | null>(null);
const copied = ref(false);

let requestVersion = 0;
let timer: ReturnType<typeof setTimeout> | undefined;

const budgetOptions = [
  { value: '800', label: '约 800 tokens（2,400 字）' },
  { value: '1200', label: '约 1,200 tokens（3,600 字）' },
  { value: '2000', label: '约 2,000 tokens（6,000 字）' },
];
const budgetChips = [800, 1200, 2000];

const repoOptions = computed(() =>
  props.repositories.map(repo => ({ value: repo.id, label: repo.name })),
);
const targetRepository = computed(() =>
  props.repositories.find(repo => repo.id === selectedRepoId.value) ?? null,
);
const repoTopics = computed(() =>
  props.topics.filter(topic => topic.repositoryId === selectedRepoId.value),
);
const budgetTokenNum = computed(() => Number(budgetTokens.value) || 1200);
const maxChars = computed(() => budgetTokenNum.value * 3);

const meterRatio = computed(() => {
  if (!contextResult.value) return 0;
  return Math.min(100, Math.round((contextResult.value.estimatedTokens / budgetTokenNum.value) * 100));
});

const statusLabel = computed(() => {
  if (!selectedRepoId.value) return '无任务';
  if (loading.value) return '正在装配上下文…';
  if (contextResult.value?.truncated) return '预算不足 · 已按字符上限裁剪';
  if (repoTopics.value.some(t => t.stale)) return '包含待更新主题（仅提供索引）';
  if (!repoTopics.value.length) return '无相关主题';
  return '可由助手通过 MCP 读取';
});

watch(() => props.repositoryId, id => {
  if (id) selectedRepoId.value = id;
  else if (!selectedRepoId.value && props.repositories.length) selectedRepoId.value = props.repositories[0].id;
}, { immediate: true });

watch(() => props.repositories, list => {
  if (!list.some(r => r.id === selectedRepoId.value)) {
    selectedRepoId.value = props.repositoryId ?? list[0]?.id ?? '';
  }
});

async function loadContext() {
  if (!selectedRepoId.value || !isTauri()) {
    contextResult.value = null;
    return;
  }
  const version = ++requestVersion;
  loading.value = true;
  error.value = '';
  try {
    const res = await topicContext(selectedRepoId.value, taskQuery.value.trim(), maxChars.value);
    if (version === requestVersion) contextResult.value = res;
  } catch (cause) {
    if (version === requestVersion) error.value = String(cause);
  } finally {
    if (version === requestVersion) loading.value = false;
  }
}

watch([selectedRepoId, maxChars], () => {
  clearTimeout(timer);
  void loadContext();
}, { immediate: true });

watch(taskQuery, () => {
  clearTimeout(timer);
  timer = setTimeout(() => { void loadContext(); }, 220);
});

async function copyPreview() {
  if (!contextResult.value?.text) return;
  try {
    await navigator.clipboard.writeText(contextResult.value.text);
    copied.value = true;
    setTimeout(() => { copied.value = false; }, 2000);
  } catch {
    copied.value = false;
  }
}
</script>

<template>
  <section class="context-workbench" data-testid="project-context-panel">
    <header class="context-header">
      <div>
        <h1>项目上下文</h1>
        <p>{{ targetRepository?.name ?? '未选择项目' }} · 由助手按需通过 MCP 读取，不后台强行注入</p>
      </div>
      <div class="context-header-actions">
        <button type="button" class="button" :disabled="loading || !selectedRepoId" @click="loadContext">
          <RefreshCw :size="15" :class="{ spinning: loading }" />刷新预览
        </button>
        <button type="button" class="button primary" :disabled="!contextResult?.text" data-testid="copy-context-preview" @click="copyPreview">
          <Check v-if="copied" :size="15" /><Copy v-else :size="15" />
          {{ copied ? '已复制预览' : '复制预览' }}
        </button>
      </div>
    </header>

    <div class="context-grid">
      <aside class="context-controls glass-surface">
        <section v-if="!repositoryId && repoOptions.length">
          <label class="control-label">目标项目</label>
          <AppSelect v-model="selectedRepoId" :options="repoOptions" aria-label="目标项目" data-testid="context-repo-select" />
        </section>

        <section>
          <h2>本次任务</h2>
          <textarea
            v-model="taskQuery"
            rows="4"
            placeholder="输入本次开发任务或排查目标，调用后端匹配相关记忆与主题…"
            data-testid="context-task-input"
          />
        </section>

        <section>
          <label class="control-label">内容预算（估算 · 上限 {{ maxChars.toLocaleString('en-US') }} 字符）</label>
          <AppSelect v-model="budgetTokens" :options="budgetOptions" aria-label="内容预算" data-testid="context-budget-select" />
          <div class="budget-chips">
            <button
              v-for="val in budgetChips"
              :key="val"
              type="button"
              :class="{ active: budgetTokenNum === val }"
              @click="budgetTokens = String(val)"
            >{{ val.toLocaleString('en-US') }} tok</button>
          </div>
        </section>
      </aside>

      <section class="context-preview">
        <header class="preview-head">
          <div>
            <h2>预览</h2>
            <span class="preview-status">{{ statusLabel }}</span>
          </div>
          <span class="token-pill" :class="{ warn: contextResult?.truncated }">
            约 {{ (contextResult?.estimatedTokens ?? 0).toLocaleString('en-US') }} tokens（估算）
          </span>
        </header>

        <div class="budget-meter" aria-hidden="true">
          <div class="budget-fill" :style="{ width: `${meterRatio}%` }" />
        </div>
        <div class="meter-meta">
          <span>字符数：{{ (contextResult?.text.length ?? 0).toLocaleString('en-US') }} / {{ (contextResult?.maxChars ?? maxChars).toLocaleString('en-US') }}</span>
          <span>{{ contextResult?.truncated ? '已触发硬预算裁剪' : '未超出内容预算' }}</span>
        </div>

        <p v-if="error" class="inline-error" role="alert">{{ error }}</p>
        <div v-else-if="!selectedRepoId" class="preview-empty">请先接入仓库或项目文件夹。</div>
        <div v-else-if="contextResult?.text" class="context-text-preview">
          <pre data-testid="context-preview-text">{{ contextResult.text }}</pre>
        </div>
        <p v-else class="preview-empty">{{ loading ? '正在计算任务上下文…' : '当前项目与任务下暂无可装配的记忆或主题。' }}</p>

        <div v-if="repoTopics.length" class="preview-section">
          <h3>项目主题索引</h3>
          <div class="expand-topics">
            <button
              v-for="topic in repoTopics"
              :key="topic.id"
              type="button"
              class="expand-topic-row"
              @click="emit('openTopic', topic.id)"
            >
              <NotebookTabs :size="16" :class="{ warn: topic.stale }" />
              <strong>{{ topic.title }}</strong>
              <span v-if="topic.stale" class="stale-pill">待更新 · 仅提供索引</span>
              <small>{{ topic.members.length }} 条记忆</small>
            </button>
          </div>
        </div>
      </section>
    </div>
  </section>
</template>

<style scoped>
.context-workbench { flex: 1; min-width: 0; min-height: 0; display: flex; flex-direction: column; gap: 18px; overflow-y: auto; padding: 6px 0 16px; }
.context-header { display: flex; align-items: center; justify-content: space-between; gap: 16px; flex-wrap: wrap; }
.context-header h1 { font-size: var(--font-size-page); font-weight: 650; margin: 0; }
.context-header p { margin-top: 6px; color: var(--muted); font-size: 13px; }
.context-header-actions { display: flex; align-items: center; gap: 10px; }
.context-grid { display: grid; grid-template-columns: minmax(290px, 360px) minmax(0, 1fr); gap: 16px; align-items: start; }
.context-controls { padding: 22px; border-radius: var(--radius-panel); display: grid; gap: 20px; }
.context-controls h2, .control-label { font-size: 14px; font-weight: 600; margin: 0 0 10px; display: block; }
.context-controls textarea {
  width: 100%; resize: vertical; padding: 12px; border: 1px solid var(--line); border-radius: 12px;
  background: var(--bg); color: var(--fg); font-size: 13px; line-height: 1.65;
}
.budget-chips { display: grid; grid-template-columns: repeat(3, 1fr); gap: 8px; margin-top: 10px; }
.budget-chips button {
  padding: 6px 8px; border: 1px solid var(--line); border-radius: 8px; background: var(--bg);
  color: var(--muted); font-size: 12px; font-weight: 500;
}
.budget-chips button.active { background: var(--soft); border-color: var(--accent-line); color: var(--accent-text); font-weight: 600; }

.context-preview {
  padding: 24px 28px; border: 1px solid var(--glass-edge); border-radius: var(--radius-shell);
  background: var(--bg); box-shadow: var(--glass-shadow); display: grid; gap: 16px;
}
.preview-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.preview-head > div { display: flex; align-items: center; gap: 12px; }
.preview-head h2 { font-size: 18px; font-weight: 600; }
.preview-status { font-size: 12px; color: var(--muted); }
.token-pill {
  padding: 4px 12px; border-radius: 999px; font-size: 12px; font-weight: 550;
  background: var(--soft); border: 1px solid var(--accent-line); color: var(--accent-text);
}
.token-pill.warn { background: var(--warning-soft); border-color: var(--warning-line); color: var(--warning); }
.budget-meter { height: 8px; border-radius: 4px; background: var(--side); overflow: hidden; }
.budget-fill { height: 100%; background: var(--accent); border-radius: 4px; transition: width .2s; }
.meter-meta { display: flex; justify-content: space-between; gap: 12px; flex-wrap: wrap; font-size: 12px; color: var(--muted); }
.context-text-preview pre {
  margin: 0; padding: 16px; border: 1px solid var(--line); border-radius: 12px;
  background: var(--side); font: 13px/1.75 Menlo, Consolas, "PingFang SC", monospace;
  white-space: pre-wrap; overflow-wrap: anywhere;
}
.preview-section { padding-top: 16px; border-top: 1px solid var(--line); }
.preview-section h3 { font-size: 15px; font-weight: 600; margin-bottom: 12px; }
.preview-empty { font-size: 13px; color: var(--muted); }
.expand-topics { display: grid; gap: 8px; }
.expand-topic-row {
  display: flex; align-items: center; gap: 10px; width: 100%; padding: 11px 14px;
  border: 1px solid var(--line); border-radius: 11px; background: var(--side); text-align: left;
}
.expand-topic-row:hover { border-color: var(--accent-line); background: var(--soft); }
.expand-topic-row > svg { color: var(--accent-text); flex-shrink: 0; }
.expand-topic-row > svg.warn { color: var(--warning); }
.expand-topic-row strong { font-size: 13.5px; font-weight: 550; color: var(--accent-text); }
.stale-pill {
  padding: 2px 9px; border-radius: 999px; font-size: 11.5px; font-weight: 550;
  background: var(--warning-soft); border: 1px solid var(--warning-line); color: var(--warning);
}
.expand-topic-row small { margin-left: auto; font-size: 12px; color: var(--muted); }

@media (max-width: 960px) {
  .context-grid { grid-template-columns: 1fr; }
}
</style>
