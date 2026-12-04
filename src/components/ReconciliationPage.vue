<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import { ArrowLeft, ArrowRight, Check, RefreshCw, ShieldCheck, Sparkles } from 'lucide-vue-next';
import {
  applyReconciliation, previewReconciliation,
  topicList, topicTaskApply, topicTaskList, topicTaskPrepare, topicDraftList, topicDraftApply, topicBatch,
} from '../api';
import type { TopicBatchAction } from '../api';
import type { ReconcileCandidate, ReconcileSelection, Topic, TopicTask, TopicDraft } from '../types';

const props = defineProps<{
  repositoryId: string | null;
}>();

const emit = defineEmits<{
  back: [];
  applied: [count: number];
  topicApplied: [topic: Topic];
  batchChanged: [];
  openMemory: [id: string];
}>();

const candidates = ref<ReconcileCandidate[]>([]);
const tasks = ref<TopicTask[]>([]);
const topics = ref<Topic[]>([]);
const drafts = ref<TopicDraft[]>([]);
const selectedDraftId = ref<string | null>(null);
const checked = ref<Record<string, string>>({});
const loading = ref(false);
const applying = ref(false);
const error = ref('');
const activeTab = ref<'topics' | 'drafts' | 'legacy'>('topics');
const selectedCandidateKey = ref<string | null>(null);
const selectedTopicTaskKey = ref<string | null>(null);
const selectedBatchKeys = ref(new Set<string>());
const batchStatus = ref('');
const batchErrors = ref<{ id: string; title: string; error: string }[]>([]);

const topicsById = computed(() => new Map(topics.value.map(item => [item.id, item])));

const activeTasks = computed(() => tasks.value.filter(task => task.status !== 'applied'));
const staleTopicsWithoutTask = computed(() =>
  topics.value.filter(topic => topic.stale && !activeTasks.value.some(task => task.topicId === topic.id)),
);

type TopicQueueItem =
  | { key: string; kind: 'task'; topic: Topic | null; task: TopicTask }
  | { key: string; kind: 'stale'; topic: Topic; task: null };

const topicQueue = computed<TopicQueueItem[]>(() => [
  ...activeTasks.value.map(task => ({
    key: `task:${task.id}`,
    kind: 'task' as const,
    topic: topicsById.value.get(task.topicId) ?? null,
    task,
  })),
  ...staleTopicsWithoutTask.value.map(topic => ({
    key: `stale:${topic.id}`,
    kind: 'stale' as const,
    topic,
    task: null,
  })),
]);

const pendingDrafts = computed(() => drafts.value.filter(item => item.status === 'review'));
const activeDraft = computed(() => pendingDrafts.value.find(item => item.id === selectedDraftId.value) ?? pendingDrafts.value[0] ?? null);
const totalPending = computed(() => candidates.value.length + topicQueue.value.length + pendingDrafts.value.length);
const selectedCount = computed(() => Object.keys(checked.value).length);

const activeCandidate = computed(() => {
  if (!candidates.value.length) return null;
  return candidates.value.find(item => `${item.previousId}:${item.currentId}` === selectedCandidateKey.value) ?? candidates.value[0];
});

const activeTopicItem = computed(() => {
  if (!topicQueue.value.length) return null;
  return topicQueue.value.find(item => item.key === selectedTopicTaskKey.value) ?? topicQueue.value[0];
});

function taskConflict({ task, topic }: TopicQueueItem): boolean {
  return !!task && (task.status === 'conflict' || !topic || topic.revision !== task.topicRevision
    || topic.members.length !== task.members.length || topic.members.some((member, index) =>
      member.memoryId !== task.members[index].memoryId || member.currentRevision !== task.members[index].currentRevision));
}

const activeTaskConflict = computed(() => !!activeTopicItem.value && taskConflict(activeTopicItem.value));

type BatchItem = { key: string; id: string; title: string; action: TopicBatchAction | 'copy' };

const batchItems = computed<BatchItem[]>(() => {
  if (activeTab.value === 'drafts') {
    return pendingDrafts.value.map(draft => ({ key: draft.id, id: draft.id, title: draft.title, action: 'applyDraft' }));
  }
  if (activeTab.value !== 'topics') return [];
  const items: BatchItem[] = [];
  for (const item of topicQueue.value) {
    if (!item.topic) continue;
    const { id, title } = item.topic;
    if (!item.task || taskConflict(item)) items.push({ key: item.key, id, title, action: 'prepare' });
    else if (item.task.status === 'review') items.push({ key: item.key, id: item.task.id, title, action: 'applyTask' });
    else if (item.task.status === 'waiting') items.push({ key: item.key, id: item.task.id, title, action: 'copy' });
  }
  return items;
});

const batchKeys = computed(() => new Set(batchItems.value.map(item => item.key)));
const selectedBatchItems = computed(() => batchItems.value.filter(item => selectedBatchKeys.value.has(item.key)));
const batchActions = computed(() => ([
  { action: 'prepare', label: '创建或刷新整理任务' },
  { action: 'copy', label: '复制助手任务' },
  { action: 'applyTask', label: '采用主题更新' },
  { action: 'applyDraft', label: '采用主题草稿' },
] as const).map(item => ({ ...item, count: selectedBatchItems.value.filter(row => row.action === item.action).length })));

const date = (value: string | null) => (value ? new Date(value).toLocaleString('zh-CN', { hour12: false }) : '未记录');

function taskStatusInfo(item: TopicQueueItem) {
  if (!item.task) return { label: '来源更新 · 尚未创建任务', tone: 'amber' };
  const status = item.task.status;
  if (status === 'conflict') return { label: '修订冲突需刷新', tone: 'amber' };
  if (status === 'review') {
    return taskConflict(item) ? { label: '修订冲突需刷新', tone: 'amber' } : { label: '待审阅', tone: 'blue' };
  }
  if (status === 'claimed') return { label: `处理中${item.task.claimant ? ` · ${item.task.claimant}` : ''}`, tone: 'blue' };
  if (status === 'applied') return { label: '已采用', tone: 'green' };
  return { label: '等待助手', tone: 'gray' };
}

async function preview() {
  if (!isTauri()) return;
  loading.value = true;
  error.value = '';
  try {
    const [reconcileRows, taskRows, topicRows, draftRows] = await Promise.all([
      previewReconciliation(props.repositoryId),
      topicTaskList(props.repositoryId),
      topicList(props.repositoryId),
      topicDraftList(props.repositoryId),
    ]);
    candidates.value = reconcileRows;
    tasks.value = taskRows;
    topics.value = topicRows;
    drafts.value = draftRows;
    checked.value = {};
    if (!topicQueue.value.length && activeTab.value === 'topics' && pendingDrafts.value.length) activeTab.value = 'drafts';
    else if (!topicQueue.value.length && activeTab.value === 'topics' && reconcileRows.length) {
      activeTab.value = 'legacy';
    }
    selectedBatchKeys.value = new Set([...selectedBatchKeys.value].filter(key => batchKeys.value.has(key)));
  } catch (cause) {
    error.value = String(cause);
  } finally {
    loading.value = false;
  }
}

async function applyBatch(action: BatchItem['action']) {
  const selected = selectedBatchItems.value.filter(item => item.action === action);
  if (action === 'copy') {
    error.value = '';
    batchStatus.value = '';
    batchErrors.value = [];
    try {
      const ids = selected.map(item => item.id).join('\n');
      await navigator.clipboard.writeText(`请使用 KnowTrace MCP 逐项整理以下任务。对每项调用 claim_memory_task，以同一 claimant 核对来源原文并调用 submit_memory_task。无法完成时释放该任务。\n${ids}`);
      batchStatus.value = `已复制 ${selected.length} 项整理任务`;
    } catch (cause) {
      error.value = `无法复制助手任务 · ${String(cause)}`;
    }
    return;
  }
  const byId = new Map(selected.map(item => [item.id, item]));
  applying.value = true;
  batchStatus.value = '';
  batchErrors.value = [];
  error.value = '';
  try {
    const results = await topicBatch(action, [...byId.keys()]);
    const label = batchActions.value.find(item => item.action === action)?.label;
    let count = 0;
    for (const result of results) {
      const item = byId.get(result.id)!;
      if (result.error) batchErrors.value.push({ id: result.id, title: item.title, error: result.error });
      else {
        count++;
        selectedBatchKeys.value.delete(item.key);
      }
    }
    batchStatus.value = `${label} ${count} 项${batchErrors.value.length ? `，${batchErrors.value.length} 项未完成` : ''}`;
    await preview();
    emit('batchChanged');
  } catch (cause) {
    error.value = String(cause);
  } finally {
    applying.value = false;
  }
}

function choose(candidate: ReconcileCandidate, enabled: boolean) {
  if (enabled) checked.value[candidate.previousId] = candidate.currentId;
  else delete checked.value[candidate.previousId];
}

async function applySingle(candidate: ReconcileCandidate) {
  applying.value = true;
  error.value = '';
  try {
    const count = await applyReconciliation([{
      previousId: candidate.previousId,
      currentId: candidate.currentId,
      previousRevision: candidate.previousRevision,
      currentRevision: candidate.currentRevision,
    }]);
    emit('applied', count);
    await preview();
  } catch (cause) {
    error.value = String(cause);
  } finally {
    applying.value = false;
  }
}

async function apply() {
  applying.value = true;
  error.value = '';
  try {
    const choices: ReconcileSelection[] = candidates.value
      .filter(candidate => checked.value[candidate.previousId] === candidate.currentId)
      .map(({ previousId, currentId, previousRevision, currentRevision }) => ({
        previousId,
        currentId,
        previousRevision,
        currentRevision,
      }));
    emit('applied', await applyReconciliation(choices));
    await preview();
  } catch (cause) {
    error.value = String(cause);
  } finally {
    applying.value = false;
  }
}

function skipCandidate(candidate: ReconcileCandidate) {
  delete checked.value[candidate.previousId];
  const idx = candidates.value.findIndex(item => item.previousId === candidate.previousId && item.currentId === candidate.currentId);
  const next = candidates.value[(idx + 1) % Math.max(1, candidates.value.length)];
  if (next) selectedCandidateKey.value = `${next.previousId}:${next.currentId}`;
}

async function prepareTaskForTopic(topicId: string) {
  applying.value = true;
  error.value = '';
  try {
    const task = await topicTaskPrepare(topicId);
    await preview();
    selectedTopicTaskKey.value = `task:${task.id}`;
  } catch (cause) {
    error.value = String(cause);
  } finally {
    applying.value = false;
  }
}

async function applyTask(taskId: string) {
  applying.value = true;
  error.value = '';
  try {
    const updated = await topicTaskApply(taskId);
    emit('topicApplied', updated);
    await preview();
  } catch (cause) {
    error.value = String(cause);
  } finally {
    applying.value = false;
  }
}

async function applyDraft(id: string) {
  applying.value = true;
  error.value = '';
  try {
    const topic = await topicDraftApply(id);
    emit('topicApplied', topic);
    await preview();
  } catch (cause) { error.value = String(cause); }
  finally { applying.value = false; }
}

watch(activeTab, () => { selectedBatchKeys.value.clear(); });
watch(() => props.repositoryId, () => {
  selectedBatchKeys.value.clear();
  batchStatus.value = '';
  batchErrors.value = [];
  selectedTopicTaskKey.value = null;
  selectedDraftId.value = null;
  selectedCandidateKey.value = null;
  void preview();
});
onMounted(() => { void preview(); });
</script>

<template>
  <section class="reconcile-page" data-testid="reconcile-page">
    <button class="text-button" :disabled="applying" @click="emit('back')">
      <ArrowLeft :size="16" />返回记忆工作台
    </button>

    <header class="reconcile-header">
      <div>
        <h1>记忆整理</h1>
        <p class="muted">主题更新、依据核对与旧记忆承接</p>
      </div>
      <div class="reconcile-header-right">
        <span class="pending-badge">{{ totalPending }} 项待处理</span>
        <button type="button" class="button" :disabled="loading || applying" @click="preview">
          <RefreshCw :size="14" :class="{ spinning: loading }" />刷新
        </button>
        <button
          v-if="activeTab === 'legacy' && selectedCount"
          class="button primary"
          :disabled="loading || applying"
          @click="apply"
        >将 {{ selectedCount }} 条标为已被替代</button>
      </div>
    </header>

    <nav class="reconcile-tabs" aria-label="整理分类">
      <button type="button" :disabled="applying" :class="{ active: activeTab === 'topics' }" data-testid="reconcile-tab-topics" @click="activeTab = 'topics'">
        主题更新 {{ topicQueue.length }}
      </button>
      <button type="button" :disabled="applying" :class="{ active: activeTab === 'drafts' }" data-testid="reconcile-tab-drafts" @click="activeTab = 'drafts'">主题草稿 {{ pendingDrafts.length }}</button>
      <button type="button" :disabled="applying" :class="{ active: activeTab === 'legacy' }" data-testid="reconcile-tab-legacy" @click="activeTab = 'legacy'">
        旧记忆承接 {{ candidates.length }}
      </button>
    </nav>

    <p v-if="error" class="search-error" role="alert">
      {{ error }} <button class="text-button" :disabled="applying" @click="preview">重新加载</button>
    </p>
    <p v-if="batchStatus" role="status">{{ batchStatus }}</p>
    <ul v-if="batchErrors.length" class="batch-errors search-error" role="alert">
      <li v-for="failure in batchErrors" :key="failure.id">{{ failure.title }} · {{ failure.error }}</li>
    </ul>
    <div v-if="!loading && batchItems.length" class="batch-toolbar" aria-label="批量整理">
      <label class="reconcile-choose">
        <input type="checkbox" :disabled="applying"
          :checked="selectedBatchItems.length === batchItems.length"
          :indeterminate="selectedBatchItems.length > 0 && selectedBatchItems.length < batchItems.length"
          data-testid="reconcile-batch-all"
          @change="selectedBatchKeys = ($event.target as HTMLInputElement).checked ? new Set(batchKeys) : new Set()" />
        全选可处理项 · 已选 {{ selectedBatchItems.length }} 项
      </label>
      <button v-for="item in batchActions.filter(item => item.count)" :key="item.action" type="button"
        class="button primary" :disabled="applying" :data-testid="`reconcile-batch-${item.action}`" @click="applyBatch(item.action)">
        {{ item.label }} {{ item.count }} 项
      </button>
    </div>
    <p v-if="loading" role="status">正在加载整理队列…</p>

    <div v-else-if="activeTab === 'drafts'" class="reconcile-workspace">
      <aside class="reconcile-list-panel glass-surface">
        <h2>待审阅草稿</h2>
        <div v-for="draft in pendingDrafts" :key="draft.id" class="batch-row">
          <input v-model="selectedBatchKeys" type="checkbox" :value="draft.id" :aria-label="`选中草稿：${draft.title}`" :disabled="applying" />
          <button type="button" class="candidate-card" :class="{ selected: activeDraft?.id === draft.id }" @click="selectedDraftId = draft.id">
            <strong>{{ draft.title }}</strong><p>{{ draft.content }}</p><small>{{ draft.memoryIds.length }} 条来源</small>
          </button>
        </div>
        <p v-if="!pendingDrafts.length" class="muted">暂无主题草稿</p>
      </aside>
      <section v-if="activeDraft" class="reconcile-review-panel">
        <header class="review-head"><h2>{{ activeDraft.title }}</h2><span class="review-pill blue">待审阅</span></header>
        <div class="compare-box suggested"><p>{{ activeDraft.content }}</p></div>
        <section class="evidence-check-section"><h3>来源事项</h3>
          <div v-for="id in activeDraft.memoryIds" :key="id" class="evidence-row-item"><span>{{ id }}</span><button class="text-button" @click="emit('openMemory', id)">查看原文 ↗</button></div>
        </section>
        <footer class="review-footer"><button class="button primary" :disabled="applying" data-testid="apply-topic-draft" @click="applyDraft(activeDraft.id)">采用草稿</button></footer>
      </section>
    </div>
    <div v-else-if="activeTab === 'topics'" class="reconcile-workspace">
      <aside class="reconcile-list-panel glass-surface">
        <h2>待处理主题</h2>
        <div class="reconcile-candidate-list">
          <div v-for="item in topicQueue" :key="item.key" class="batch-row">
            <input v-if="batchKeys.has(item.key)" v-model="selectedBatchKeys" type="checkbox" :value="item.key"
              :aria-label="`选中主题：${item.topic?.title}`" :disabled="applying" />
            <button type="button" class="candidate-card" :class="{ selected: activeTopicItem?.key === item.key }" @click="selectedTopicTaskKey = item.key">
              <strong>{{ item.topic?.title ?? item.task?.topicId }}</strong>
              <p>{{ item.topic?.content ?? '来源或主题信息已更新' }}</p>
              <small>{{ taskStatusInfo(item).label }}</small>
            </button>
          </div>
          <p v-if="!topicQueue.length" class="muted">当前范围没有待处理的主题更新任务。</p>
        </div>

        <div class="local-check-card">
          <header><ShieldCheck :size="17" /><strong>本地检查已完成</strong></header>
          <p>主题整理任务：{{ activeTasks.length }} 项</p>
          <p>旧记忆承接候选：{{ candidates.length }} 项待确认</p>
        </div>
      </aside>

      <section v-if="activeTopicItem" class="reconcile-review-panel" data-testid="topic-task-review">
        <header class="review-head">
          <div>
            <h2>{{ activeTopicItem.topic?.title ?? activeTopicItem.task?.topicId }}</h2>
            <p v-if="activeTopicItem.task">
              {{ activeTopicItem.task.claimant ? `${activeTopicItem.task.claimant} · ` : '' }}
              {{ activeTopicItem.task.members.length }} 条来源 · 任务创建于 {{ date(activeTopicItem.task.createdAt) }}
            </p>
            <p v-else>来源记忆已有新版本，可创建整理任务等待助手领取</p>
          </div>
          <span class="review-pill" :class="taskStatusInfo(activeTopicItem).tone">
            {{ taskStatusInfo(activeTopicItem).label }}
          </span>
        </header>

        <div v-if="activeTopicItem.task?.status === 'review'" class="reconcile-comparison">
          <div class="compare-box">
            <header><span>原主题</span><small>v{{ activeTopicItem.task.topicRevision }}</small></header>
            <p>{{ activeTopicItem.topic?.content ?? '（主题已不可读）' }}</p>
          </div>
          <ArrowRight :size="18" class="compare-arrow" />
          <div class="compare-box suggested">
            <header><span>建议更新（助手提交）</span><small>v{{ activeTopicItem.task.topicRevision + 1 }}</small></header>
            <p>{{ activeTopicItem.task.proposal }}</p>
          </div>
        </div>

        <div v-else class="task-waiting-box" role="status">
          <template v-if="!activeTopicItem.task">
            <strong>尚未创建整理任务</strong>
            <p>点击下方按钮创建待领取任务；主题结论由编码助手核对原文后提交，前端不凭摘要生成结论。</p>
          </template>
          <template v-else-if="activeTopicItem.task.status === 'waiting'">
            <strong>等待助手领取</strong>
            <p>该任务已在整理队列中（{{ activeTopicItem.task.id }}），等待已接入的编码助手领取并提交更新建议。</p>
          </template>
          <template v-else-if="activeTopicItem.task.status === 'claimed'">
            <strong>助手处理中</strong>
            <p>当前由 {{ activeTopicItem.task.claimant || '助手' }} 领取整理，正在核对来源依据。</p>
          </template>
          <template v-else-if="activeTopicItem.task.status === 'conflict' || activeTaskConflict">
            <strong>修订冲突需刷新</strong>
            <p>主题或来源事项在提交后发生变更，需要刷新整理任务重新核对。</p>
          </template>
        </div>

        <section v-if="activeTopicItem.topic || activeTopicItem.task" class="evidence-check-section">
          <h3>核对依据</h3>
          <div class="evidence-row-list">
            <div
              v-for="member in (activeTopicItem.task?.members ?? activeTopicItem.topic?.members ?? [])"
              :key="member.memoryId"
              class="evidence-row-item"
            >
              <span>{{ member.title ?? member.memoryId }}</span>
              <span class="rev-tag">{{ member.changed ? '有更新' : '已引用' }}</span>
              <button type="button" class="text-button" @click="emit('openMemory', member.memoryId)">查看原文 ↗</button>
            </div>
          </div>
        </section>

        <footer class="review-footer">
          <button
            v-if="!activeTopicItem.task || activeTaskConflict"
            type="button"
            class="button primary"
            :disabled="applying || !activeTopicItem.topic"
            data-testid="prepare-reconcile-task"
            @click="prepareTaskForTopic(activeTopicItem.topic!.id)"
          ><Sparkles :size="15" />{{ activeTaskConflict ? '刷新整理任务' : '创建整理任务' }}</button>
          <button
            v-else-if="activeTopicItem.task.status === 'review'"
            type="button"
            class="button primary"
            :disabled="applying"
            data-testid="apply-topic-task"
            @click="applyTask(activeTopicItem.task.id)"
          ><Check :size="15" />采用更新</button>
        </footer>
      </section>
      <div v-else class="reconcile-review-empty">
        <p class="muted">当前所有主题均无待处理的更新任务。</p>
      </div>
    </div>

    <div v-else class="reconcile-workspace">
      <aside class="reconcile-list-panel glass-surface">
        <h2>待处理承接</h2>
        <div class="reconcile-candidate-list">
          <button
            v-for="item in candidates"
            :key="item.previousId + item.currentId"
            type="button"
            class="candidate-card"
            :class="{ selected: activeCandidate?.previousId === item.previousId && activeCandidate?.currentId === item.currentId }"
            @click="selectedCandidateKey = `${item.previousId}:${item.currentId}`"
          >
            <strong>{{ item.previousTitle }}</strong>
            <p>{{ item.currentTitle }}</p>
            <small>旧记忆承接 · {{ date(item.currentAsOf) }}</small>
          </button>
          <p v-if="!candidates.length" class="muted">当前范围没有待整理的旧记忆承接候选。</p>
        </div>

        <div class="local-check-card">
          <header><ShieldCheck :size="17" /><strong>本地检查已完成</strong></header>
          <p>旧记忆承接候选：{{ candidates.length }} 项待确认</p>
          <p>主题整理任务：{{ activeTasks.length }} 项</p>
        </div>
      </aside>

      <section v-if="activeCandidate" class="reconcile-review-panel">
        <header class="review-head">
          <div>
            <h2>{{ activeCandidate.previousTitle }}</h2>
            <p>旧记忆承接 · 需人工对照原文后确认</p>
          </div>
          <span class="review-pill blue">待审阅</span>
        </header>

        <label class="reconcile-choose">
          <input
            type="checkbox"
            :checked="checked[activeCandidate.previousId] === activeCandidate.currentId"
            :disabled="applying"
            @change="choose(activeCandidate, ($event.target as HTMLInputElement).checked)"
          />
          加入批量应用列表（确认旧记录由右侧事项承接）
        </label>

        <div class="reconcile-comparison">
          <div class="compare-box">
            <header><span>原记录</span><small>{{ date(activeCandidate.previousAsOf) }}</small></header>
            <h3>{{ activeCandidate.previousTitle }}</h3>
            <p>{{ activeCandidate.previousConclusion }}</p>
          </div>
          <ArrowRight :size="18" class="compare-arrow" />
          <div class="compare-box suggested">
            <header><span>承接记录</span><small>{{ date(activeCandidate.currentAsOf) }}</small></header>
            <h3>{{ activeCandidate.currentTitle }}</h3>
            <p>{{ activeCandidate.currentConclusion }}</p>
          </div>
        </div>

        <section class="evidence-check-section">
          <h3>核对依据</h3>
          <details open>
            <summary>原记录原文依据（{{ activeCandidate.previousEvidence.length }}）</summary>
            <blockquote v-for="source in activeCandidate.previousEvidence" :key="source.sourceId">
              {{ source.quote ?? '原文未定位' }}
            </blockquote>
          </details>
          <details open>
            <summary>承接记录原文依据（{{ activeCandidate.currentEvidence.length }}）</summary>
            <blockquote v-for="source in activeCandidate.currentEvidence" :key="source.sourceId">
              {{ source.quote ?? '原文未定位' }}
            </blockquote>
          </details>
        </section>

        <footer class="review-footer">
          <button type="button" class="button" :disabled="applying" @click="skipCandidate(activeCandidate)">暂不采用</button>
          <button type="button" class="button primary" :disabled="applying" @click="applySingle(activeCandidate)">
            <Check :size="15" />采用承接
          </button>
        </footer>
      </section>
      <div v-else class="reconcile-review-empty">
        <p class="muted">当前范围没有需要审阅的旧记忆承接项。</p>
      </div>
    </div>
  </section>
</template>

<style scoped>
.reconcile-page { padding: clamp(16px, 3vw, 32px); height: 100%; overflow: auto; display: flex; flex-direction: column; gap: 16px; }
.reconcile-header { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 12px; }
.reconcile-header h1 { font-size: var(--font-size-page); margin-bottom: 4px; }
.reconcile-header-right { display: flex; align-items: center; gap: 12px; }
.pending-badge { padding: 4px 12px; border-radius: 999px; background: var(--side); border: 1px solid var(--line); font-size: 12px; color: var(--muted); }
.reconcile-tabs { display: flex; gap: 28px; border-bottom: 1px solid var(--line); }
.reconcile-tabs button { position: relative; border: 0; background: transparent; padding: 8px 0 12px; color: var(--muted); font-size: 13.5px; font-weight: 500; }
.reconcile-tabs button.active { color: var(--accent-text); font-weight: 600; }
.reconcile-tabs button.active::after { content: ''; position: absolute; left: 0; right: 0; bottom: 0; height: 2px; background: var(--accent); }
.reconcile-workspace { display: grid; grid-template-columns: minmax(280px, 340px) minmax(0, 1fr); gap: 16px; flex: 1; min-height: 0; align-items: start; }
.reconcile-list-panel { padding: 18px; border-radius: var(--radius-panel); display: grid; gap: 14px; }
.reconcile-list-panel h2 { font-size: 13px; color: var(--muted); }
.reconcile-candidate-list { display: grid; gap: 8px; }
.batch-toolbar { display: flex; align-items: center; flex-wrap: wrap; gap: 12px; }
.batch-errors { padding-inline-start: 24px; }
.batch-row { display: grid; grid-template-columns: 18px minmax(0, 1fr); align-items: start; gap: 8px; }
.batch-row .candidate-card { grid-column: 2; min-width: 0; }
.batch-row input { margin-top: 13px; accent-color: var(--accent); }
.candidate-card {
  text-align: left; padding: 13px; border-radius: 12px; border: 1px solid var(--line);
  background: var(--bg); display: grid; gap: 5px;
}
.candidate-card.selected { border-color: var(--accent); background: var(--soft); }
.candidate-card strong { font-size: 14px; font-weight: 600; }
.candidate-card p { font-size: 12.5px; color: var(--muted); display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow: hidden; }
.candidate-card small { font-size: 11.5px; color: var(--accent-text); }
.local-check-card {
  padding: 14px; border-radius: 12px;
  background: color-mix(in srgb, var(--bg), var(--success) 9%);
  border: 1px solid color-mix(in srgb, var(--line), var(--success) 35%);
  color: var(--success); display: grid; gap: 5px;
}
.local-check-card header { display: flex; align-items: center; gap: 7px; font-size: 13px; }
.local-check-card p { font-size: 12px; color: var(--fg); }

.reconcile-review-panel {
  padding: 24px 28px; border: 1px solid var(--line); border-radius: var(--radius-shell);
  background: var(--bg); display: grid; gap: 18px;
}
.review-head { display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; }
.review-head h2 { font-size: 21px; font-weight: 650; margin-bottom: 4px; }
.review-head p { font-size: 12.5px; color: var(--muted); }
.review-pill { padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 550; border: 1px solid var(--line); background: var(--side); color: var(--muted); white-space: nowrap; }
.review-pill.blue { background: var(--soft); border-color: var(--accent-line); color: var(--accent-text); }
.review-pill.amber { background: var(--warning-soft); border-color: var(--warning-line); color: var(--warning); }
.review-pill.green { background: color-mix(in srgb, var(--bg), var(--success) 10%); border-color: color-mix(in srgb, var(--line), var(--success) 35%); color: var(--success); }
.reconcile-choose { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--muted); }
.reconcile-choose input { accent-color: var(--accent); }
.reconcile-comparison { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); gap: 12px; align-items: stretch; }
.compare-box {
  padding: 16px; border-radius: 14px; border: 1px solid var(--line); background: var(--side);
  display: grid; gap: 10px; align-content: start; overflow-wrap: anywhere;
}
.compare-box.suggested { background: var(--soft); border-color: var(--accent-line); }
.compare-box header { display: flex; align-items: center; justify-content: space-between; font-size: 12px; color: var(--muted); }
.compare-box h3 { font-size: 15px; font-weight: 600; margin: 0; }
.compare-box p { font-size: 14px; line-height: 1.7; white-space: pre-wrap; }
.compare-arrow { align-self: center; color: var(--muted); }
.task-waiting-box {
  padding: 18px 20px; border-radius: 14px; border: 1px solid var(--line); background: var(--side); display: grid; gap: 6px;
}
.task-waiting-box strong { font-size: 15px; }
.task-waiting-box p { font-size: 13px; color: var(--muted); line-height: 1.65; }
.evidence-check-section { display: grid; gap: 10px; }
.evidence-check-section h3 { font-size: 15px; font-weight: 600; }
.evidence-row-list { display: grid; gap: 8px; }
.evidence-row-item {
  display: flex; align-items: center; gap: 10px; padding: 10px 14px;
  border-radius: 11px; border: 1px solid var(--line); background: var(--side);
}
.evidence-row-item > span:first-child { font-size: 13.5px; font-weight: 500; flex: 1; }
.rev-tag { padding: 2px 8px; border-radius: 999px; background: var(--bg); border: 1px solid var(--line); font-size: 11.5px; color: var(--muted); }
details { padding: 10px 14px; border-radius: 10px; border: 1px solid var(--line); background: var(--side); }
summary { cursor: pointer; font-size: 13px; font-weight: 550; }
blockquote { margin: 8px 0 0; padding: 6px 12px; border-inline-start: 3px solid var(--accent); white-space: pre-wrap; font-size: 13px; line-height: 1.6; }
.review-footer { padding-top: 14px; border-top: 1px solid var(--line); display: flex; justify-content: flex-end; gap: 12px; }
.reconcile-review-empty { padding: 40px; border: 1px solid var(--line); border-radius: var(--radius-shell); background: var(--bg); }

@media (max-width: 900px) {
  .reconcile-workspace, .reconcile-comparison { grid-template-columns: 1fr; }
  .compare-arrow { transform: rotate(90deg); justify-self: center; }
}
</style>
