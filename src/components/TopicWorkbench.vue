<script setup lang="ts">
import { computed, ref, watch } from 'vue';
import { isTauri } from '@tauri-apps/api/core';
import {
  ArrowLeft, ArrowRight, ArrowUpRight, CheckCheck,
  ExternalLink, NotebookTabs, Plus, RefreshCw, Sparkles, X,
} from 'lucide-vue-next';
import { memoryRead, topicRead, topicTaskPrepare } from '../api';
import type { MemoryRecord, MemorySummary, Repository, Topic, TopicInput, TopicTask } from '../types';
import AppSelect from './AppSelect.vue';

const props = defineProps<{
  repositoryId: string | null;
  repositories: Repository[];
  memories: MemorySummary[];
  topics: Topic[];
  tasks: TopicTask[];
  loading?: boolean;
  loadError?: string;
}>();

const emit = defineEmits<{
  createTopic: [input: TopicInput];
  taskPrepared: [task: TopicTask];
  openMemory: [id: string];
  openReconcile: [];
}>();

const selectedTopicId = ref<string | null>(null);
const readerTab = ref<'overview' | 'members' | 'evidence' | 'history'>('overview');
const evidenceMode = ref(false);
const activeMemberId = ref<string | null>(null);
const memberRecords = ref<Record<string, MemoryRecord>>({});
const loadingMember = ref(false);
const preparingTask = ref(false);
const prepareError = ref('');

const createDialog = ref(false);
const draftRepoId = ref(props.repositoryId ?? props.repositories[0]?.id ?? '');
const draftTitle = ref('');
const draftContent = ref('');
const draftMemoryIds = ref<string[]>([]);
const createError = ref('');

const selectedTopic = computed(() => {
  const fromList = props.topics.find(item => item.id === selectedTopicId.value) ?? props.topics[0] ?? null;
  return fromList;
});

const selectedTopicTask = computed(() =>
  selectedTopic.value ? props.tasks.find(item => item.topicId === selectedTopic.value!.id && item.status !== 'applied') ?? null : null,
);

const repoOptions = computed(() =>
  props.repositories.map(repo => ({ value: repo.id, label: repo.name })),
);

const availableMemories = computed(() =>
  props.memories.filter(m =>
    m.repositoryId === draftRepoId.value
    && m.retentionState !== 'forgotten'
    && m.conclusionState === 'current',
  ),
);

const topicMembersDetailed = computed(() => {
  if (!selectedTopic.value) return [];
  return selectedTopic.value.members.map(member => ({
    ...member,
    summary: props.memories.find(m => m.id === member.memoryId),
    record: memberRecords.value[member.memoryId],
  }));
});

const allEvidenceSources = computed(() =>
  topicMembersDetailed.value.flatMap(member =>
    (member.record?.evidenceSources ?? []).map(source => ({
      ...source,
      memoryId: member.memoryId,
      memoryTitle: member.summary?.title ?? member.title ?? member.memoryId,
    })),
  ),
);

const activeMember = computed(() =>
  topicMembersDetailed.value.find(m => m.memoryId === activeMemberId.value) ?? topicMembersDetailed.value[0] ?? null,
);

watch(() => props.repositoryId, id => {
  if (id) draftRepoId.value = id;
  else if (!draftRepoId.value && props.repositories.length) draftRepoId.value = props.repositories[0].id;
}, { immediate: true });

watch(draftRepoId, () => {
  draftMemoryIds.value = [];
});

watch(() => props.topics, list => {
  if (!list.some(t => t.id === selectedTopicId.value)) {
    selectedTopicId.value = list[0]?.id ?? null;
  }
}, { immediate: true });

watch(selectedTopicId, id => {
  prepareError.value = '';
  if (id && isTauri()) void topicRead(id).catch(() => {});
}, { immediate: true });

const memberRevisions = new Map<string, string | null>();
const memberRequests = new Map<string, number>();
watch(() => selectedTopic.value?.members ?? [], members => {
  const ids = new Set(members.slice(0, 8).map(member => member.memoryId));
  for (const id of memberRevisions.keys()) {
    if (!ids.has(id)) {
      memberRevisions.delete(id);
      memberRequests.set(id, (memberRequests.get(id) ?? 0) + 1);
      delete memberRecords.value[id];
    }
  }
  for (const member of members.slice(0, 8)) {
    const id = member.memoryId;
    if (!memberRevisions.has(id) || memberRevisions.get(id) !== member.currentRevision) {
      memberRevisions.set(id, member.currentRevision);
      const request = (memberRequests.get(id) ?? 0) + 1;
      memberRequests.set(id, request);
      delete memberRecords.value[id];
      if (member.currentRevision) void loadMemberRecord(id, request);
    }
  }
  if (!members.some(member => member.memoryId === activeMemberId.value)) {
    activeMemberId.value = members[0]?.memoryId ?? null;
  }
}, { immediate: true });

async function loadMemberRecord(id: string, request: number) {
  if (!isTauri()) return;
  loadingMember.value = true;
  try {
    const record = await memoryRead(id);
    if (memberRequests.get(id) === request) memberRecords.value[id] = record;
  } catch {
    // Member might have been deleted/unreadable -> keep backend title/changed status
  } finally {
    loadingMember.value = false;
  }
}

function openEvidenceChanges() {
  evidenceMode.value = true;
  if (selectedTopic.value && !activeMemberId.value) {
    activeMemberId.value = selectedTopic.value.members[0]?.memoryId ?? null;
  }
}

async function queueTopicTask() {
  if (!selectedTopic.value || preparingTask.value) return;
  preparingTask.value = true;
  prepareError.value = '';
  try {
    const task = await topicTaskPrepare(selectedTopic.value.id);
    emit('taskPrepared', task);
    emit('openReconcile');
  } catch (cause) {
    prepareError.value = String(cause);
  } finally {
    preparingTask.value = false;
  }
}

function submitTopic() {
  createError.value = '';
  if (!draftRepoId.value || !draftTitle.value.trim() || !draftContent.value.trim() || !draftMemoryIds.value.length) {
    createError.value = '请选择项目、填写主题标题与结论，并至少选择 1 条来源事项。';
    return;
  }
  emit('createTopic', {
    repositoryId: draftRepoId.value,
    title: draftTitle.value.trim(),
    content: draftContent.value.trim(),
    memoryIds: [...draftMemoryIds.value],
  });
  draftTitle.value = '';
  draftContent.value = '';
  draftMemoryIds.value = [];
  createDialog.value = false;
}

function taskStatusLabel(status: string) {
  if (status === 'waiting') return '等待领取';
  if (status === 'claimed') return '处理中';
  if (status === 'review') return '待审阅';
  if (status === 'conflict') return '修订冲突需刷新';
  return status;
}

function formatDate(value: string) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? value : date.toLocaleString('zh-CN', { hour12: false });
}
</script>

<template>
  <section v-if="evidenceMode && selectedTopic" class="topic-evidence-view" data-testid="topic-evidence-view">
    <header class="evidence-page-head">
      <div>
        <h1>{{ selectedTopic.title }}</h1>
        <p>{{ repositories.find(r => r.id === selectedTopic?.repositoryId)?.name ?? selectedTopic.repositoryId }} / 主题 · 依据与变更</p>
      </div>
      <button type="button" class="button" @click="evidenceMode = false">
        <ArrowLeft :size="15" />返回主题概览
      </button>
    </header>

    <div class="evidence-grid">
      <section class="evidence-main">
        <div class="evidence-section-head">
          <h2>主题当前结论</h2>
          <span class="rev-pill">引用版本 v{{ selectedTopic.revision }}</span>
          <span class="status-pill" :class="selectedTopic.stale ? 'amber' : 'green'">
            {{ selectedTopic.stale ? '待更新' : '正常' }}
          </span>
        </div>
        <p class="evidence-conclusion">{{ selectedTopic.content }}</p>

        <div v-if="selectedTopic.stale" class="stale-banner" role="status">
          <RefreshCw :size="16" />
          <div>
            <strong>来源已有新版本 · 当前主题待更新</strong>
            <p>待助手整理，刷新前不把旧主题正文作为最新结论。</p>
          </div>
        </div>

        <h3 class="evidence-list-heading">最新事项</h3>
        <div class="evidence-member-list">
          <button
            v-for="member in topicMembersDetailed"
            :key="member.memoryId"
            type="button"
            class="evidence-member-card"
            :class="{ selected: activeMember?.memoryId === member.memoryId }"
            @click="activeMemberId = member.memoryId"
          >
            <div>
              <strong>{{ member.summary?.title ?? member.title ?? member.memoryId }}</strong>
              <p>{{ member.summary?.summary ?? (member.changed ? '来源不可定位或已失效' : '点击核对原文依据') }}</p>
            </div>
            <span class="status-pill" :class="member.changed ? 'amber' : 'gray'">
              {{ member.changed ? (member.currentRevision ? '新版本' : '来源不可定位') : '已引用' }}
            </span>
          </button>
        </div>

        <p v-if="prepareError" class="inline-error" role="alert">{{ prepareError }}</p>
        <footer class="evidence-main-footer">
          <button type="button" class="button primary" :disabled="preparingTask" data-testid="prepare-topic-task" @click="queueTopicTask">
            <Sparkles :size="15" />{{ preparingTask ? '正在加入…' : '加入助手整理队列' }}
          </button>
        </footer>
      </section>

      <aside class="evidence-aside glass-surface">
        <header class="aside-head">
          <h2>原文依据</h2>
          <span class="status-pill" :class="activeMember?.record?.evidenceSources.length ? 'green' : 'gray'">
            {{ activeMember?.record?.evidenceSources.length ? '可定位' : '不可定位' }}
          </span>
        </header>

        <template v-if="activeMember">
          <p class="aside-meta">{{ activeMember.record?.source ?? activeMember.memoryId }}</p>
          <blockquote v-if="activeMember.record?.evidenceSources[0]?.quote" class="aside-quote">
            {{ activeMember.record.evidenceSources[0].quote }}
          </blockquote>
          <p v-else class="aside-empty">该事项暂无逐字引用记录，可打开完整记忆查看正文。</p>

          <div class="aside-linked">
            <span>关联事项</span>
            <strong>{{ activeMember.summary?.title ?? activeMember.title ?? activeMember.memoryId }}</strong>
          </div>
          <button
            v-if="activeMember.summary"
            type="button"
            class="button aside-open-btn"
            @click="emit('openMemory', activeMember.memoryId)"
          >
            <ExternalLink :size="14" />打开完整依据
          </button>

          <dl class="aside-revision-dl">
            <div><dt>主题引用版本</dt><dd>v{{ selectedTopic.revision }}</dd></div>
            <div><dt>来源状态</dt><dd>{{ activeMember.changed ? '来源已变化' : '与主题一致' }}</dd></div>
            <div><dt>上下文策略</dt><dd>{{ selectedTopic.stale ? '仅提供索引' : '可提供结论' }}</dd></div>
            <div><dt>整理任务</dt><dd>{{ selectedTopicTask ? taskStatusLabel(selectedTopicTask.status) : '尚未创建' }}</dd></div>
          </dl>
        </template>
      </aside>
    </div>
  </section>

  <section v-else class="topic-workbench-split" data-testid="topic-workbench">
    <div class="topic-list-col">
      <div class="topic-list-head">
        <span>全部主题</span>
        <span class="count-pill">{{ topics.length }} 个</span>
      </div>
      <p v-if="loadError" class="inline-error" role="alert">{{ loadError }}</p>
      <div class="topic-cards">
        <button
          v-for="topic in topics"
          :key="topic.id"
          type="button"
          class="topic-card"
          :class="{ selected: selectedTopic?.id === topic.id }"
          @click="selectedTopicId = topic.id"
        >
          <div class="topic-card-title">
            <NotebookTabs :size="15" />
            <strong>{{ topic.title }}</strong>
          </div>
          <p>{{ topic.content }}</p>
          <small :class="{ stale: topic.stale }">
            {{ topic.members.length }} 条记忆 · {{ topic.stale ? '来源更新' : formatDate(topic.updatedAt) }}
          </small>
        </button>
        <div v-if="!topics.length && !loading" class="topic-empty-list">
          <strong>尚未建立主题</strong>
          <p>主题用于归纳同项目的相关事项，保留原文依据链路，不替代原始记录。</p>
        </div>
      </div>
      <footer class="topic-list-footer">
        <button type="button" class="button" :disabled="!repositories.length" data-testid="new-topic-btn" @click="createDialog = true">
          <Plus :size="15" />新建主题
        </button>
      </footer>
    </div>

    <div class="topic-reader-col">
      <template v-if="selectedTopic">
        <header class="topic-reader-head">
          <div class="topic-reader-meta">
            <span class="status-pill blue">主题</span>
            <span>最后整理：{{ formatDate(selectedTopic.updatedAt) }}</span>
            <span class="status-pill" :class="selectedTopic.stale ? 'amber' : 'green'">
              {{ selectedTopic.stale ? '来源更新' : '正常' }}
            </span>
          </div>
          <h1>{{ selectedTopic.title }}</h1>
          <p class="topic-subline">{{ selectedTopic.members.length }} 条记忆 · {{ allEvidenceSources.length }} 段依据 · {{ selectedTopic.owner === 'manual' ? '人工整理' : '助手整理' }}</p>
          <nav class="topic-tabs" aria-label="主题详情">
            <button type="button" :class="{ active: readerTab === 'overview' }" @click="readerTab = 'overview'">概览</button>
            <button type="button" :class="{ active: readerTab === 'members' }" @click="readerTab = 'members'">成员记忆 {{ selectedTopic.members.length }}</button>
            <button type="button" :class="{ active: readerTab === 'evidence' }" @click="readerTab = 'evidence'">原文依据 {{ allEvidenceSources.length }}</button>
            <button type="button" :class="{ active: readerTab === 'history' }" @click="readerTab = 'history'">历史</button>
          </nav>
        </header>

        <div v-if="readerTab === 'overview'" class="topic-reader-body">
          <section>
            <h2>当前结论</h2>
            <p class="topic-conclusion-text">{{ selectedTopic.content }}</p>
          </section>

          <div v-if="selectedTopic.stale" class="stale-banner" role="status">
            <RefreshCw :size="16" />
            <div>
              <strong>部分来源事项已更新，当前主题待整理</strong>
              <p>为避免误导，项目上下文仅提供该主题索引，不会将旧结论作为最新事实注入。</p>
            </div>
          </div>
          <div v-else class="topic-callout">
            <CheckCheck :size="18" />
            <div>
              <strong>来源修订一致，可直接用于主题检索与上下文索引</strong>
              <p>所有关键结论均可回溯至成员记忆与逐字原文。</p>
            </div>
          </div>

          <section>
            <h2>关键记忆</h2>
            <div class="topic-key-memories">
              <button
                v-for="(member, index) in topicMembersDetailed"
                :key="member.memoryId"
                type="button"
                class="key-memory-row"
                @click="emit('openMemory', member.memoryId)"
              >
                <span class="row-num">{{ String(index + 1).padStart(2, '0') }}</span>
                <div>
                  <strong>{{ member.summary?.title ?? member.title ?? member.memoryId }}</strong>
                  <small>{{ member.changed ? (member.currentRevision ? '来源有更新' : '来源不可定位') : '已确认' }} · {{ member.memoryId }}</small>
                </div>
                <ArrowUpRight :size="16" />
              </button>
            </div>
          </section>
        </div>

        <div v-else-if="readerTab === 'members'" class="topic-reader-body">
          <div class="topic-key-memories">
            <button
              v-for="member in topicMembersDetailed"
              :key="member.memoryId"
              type="button"
              class="key-memory-row"
              @click="emit('openMemory', member.memoryId)"
            >
              <div>
                <strong>{{ member.summary?.title ?? member.title ?? member.memoryId }}</strong>
                <small>{{ member.summary?.summary ?? (member.changed ? '来源不可定位' : '点击打开记忆详情') }}</small>
              </div>
              <ArrowUpRight :size="16" />
            </button>
          </div>
        </div>

        <div v-else-if="readerTab === 'evidence'" class="topic-reader-body">
          <div v-if="allEvidenceSources.length" class="evidence-quotes">
            <article v-for="item in allEvidenceSources" :key="`${item.memoryId}-${item.sourceId}`" class="evidence-quote-card">
              <small>{{ item.memoryTitle }} · 轮次 {{ item.turnId || '—' }}</small>
              <blockquote>{{ item.quote ?? '原文未精确定位' }}</blockquote>
            </article>
          </div>
          <p v-else class="aside-empty">{{ loadingMember ? '正在读取原文依据…' : '暂未读取到关联原文引用。' }}</p>
        </div>

        <div v-else class="topic-reader-body">
          <p class="aside-empty">当前修订 v{{ selectedTopic.revision }} · 更新于 {{ formatDate(selectedTopic.updatedAt) }}</p>
        </div>

        <footer class="topic-reader-footer">
          <span>关联 {{ selectedTopic.members.length }} 条原始事项 · {{ allEvidenceSources.length }} 段依据</span>
          <button type="button" class="button" data-testid="view-topic-evidence" @click="openEvidenceChanges">
            查看依据与变更 <ArrowRight :size="15" />
          </button>
        </footer>
      </template>
      <div v-else class="topic-reader-empty">
        <NotebookTabs :size="28" />
        <h2>尚未建立主题</h2>
        <p>可以从已有记忆中挑选关联事项，创建主题以便于在工作台与项目上下文中快速索引。</p>
        <button type="button" class="button primary" :disabled="!repositories.length" @click="createDialog = true">
          <Plus :size="15" />新建主题
        </button>
      </div>
    </div>

    <div v-if="createDialog" class="modal-backdrop">
      <form class="modal glass-raised" role="dialog" aria-modal="true" aria-labelledby="new-topic-title" @submit.prevent="submitTopic">
        <div class="modal-heading">
          <h2 id="new-topic-title">新建主题</h2>
          <button type="button" class="icon-button" aria-label="关闭" @click="createDialog = false"><X :size="18" /></button>
        </div>
        <label v-if="!repositoryId" class="field">所属项目
          <AppSelect v-model="draftRepoId" :options="repoOptions" aria-label="所属项目" />
        </label>
        <label class="field">主题名称<input v-model="draftTitle" required placeholder="例如：模型服务与 CLI 接入" /></label>
        <label class="field">当前结论<textarea v-model="draftContent" rows="3" required placeholder="归纳该主题的当前有效结论…" /></label>
        <div class="field">
          <span>选择来源事项（{{ draftMemoryIds.length }}）</span>
          <div class="topic-member-picker">
            <label v-for="memory in availableMemories" :key="memory.id">
              <input v-model="draftMemoryIds" type="checkbox" :value="memory.id" />
              <span>{{ memory.title }}</span>
            </label>
            <p v-if="!availableMemories.length" class="muted">当前项目暂无可关联的当前记忆。</p>
          </div>
        </div>
        <p v-if="createError" class="inline-error" role="alert">{{ createError }}</p>
        <footer>
          <button type="button" class="button" @click="createDialog = false">取消</button>
          <button type="submit" class="button primary">创建主题</button>
        </footer>
      </form>
    </div>
  </section>
</template>

<style scoped>
.topic-workbench-split { display: grid; grid-template-columns: minmax(290px, 340px) minmax(0, 1fr); gap: 16px; flex: 1; min-height: 0; }
.topic-list-col {
  display: flex; flex-direction: column; min-height: 0; padding: 16px;
  border-radius: var(--radius-shell); border: 1px solid var(--glass-edge); background: var(--glass-bg, var(--side));
}
.topic-list-head { display: flex; align-items: center; justify-content: space-between; margin-bottom: 12px; font-size: 12.5px; color: var(--muted); }
.count-pill { padding: 2px 9px; border-radius: 999px; background: var(--bg); border: 1px solid var(--line); font-size: 12px; }
.topic-cards { flex: 1; min-height: 0; overflow-y: auto; display: grid; gap: 8px; align-content: start; }
.topic-card {
  width: 100%; text-align: left; padding: 14px; border: 1px solid var(--line); border-radius: 14px; background: var(--bg); display: grid; gap: 6px;
}
.topic-card.selected { border-color: var(--accent); background: var(--soft); }
.topic-card-title { display: flex; align-items: center; gap: 8px; }
.topic-card-title > svg { color: var(--accent-text); flex-shrink: 0; }
.topic-card-title strong { font-size: 14px; font-weight: 600; }
.topic-card p { font-size: 12.5px; color: var(--muted); display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow: hidden; }
.topic-card small { font-size: 11.5px; color: var(--faint); }
.topic-card small.stale { color: var(--warning); font-weight: 550; }
.topic-empty-list { padding: 20px 8px; color: var(--muted); display: grid; gap: 6px; }
.topic-empty-list p { font-size: 12.5px; line-height: 1.6; }
.topic-list-footer { padding-top: 12px; border-top: 1px solid var(--line); margin-top: 12px; }
.topic-list-footer .button { width: 100%; }

.topic-reader-col {
  display: flex; flex-direction: column; min-height: 0; padding: 26px 32px;
  border: 1px solid var(--glass-edge); border-radius: var(--radius-shell); background: var(--bg); overflow-y: auto;
}
.topic-reader-meta { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; font-size: 12.5px; color: var(--muted); }
.topic-reader-meta > span:last-child { margin-left: auto; }
.topic-reader-head h1 { font-size: 26px; font-weight: 650; margin: 14px 0 8px; }
.topic-subline { font-size: 13px; color: var(--muted); }
.topic-tabs { display: flex; gap: 26px; margin-top: 18px; border-bottom: 1px solid var(--line); }
.topic-tabs button {
  position: relative; border: 0; background: transparent; padding: 8px 0 12px;
  color: var(--muted); font-size: 13.5px; font-weight: 500;
}
.topic-tabs button.active { color: var(--accent-text); font-weight: 600; }
.topic-tabs button.active::after { content: ''; position: absolute; left: 0; right: 0; bottom: 0; height: 2px; background: var(--accent); }
.topic-reader-body { display: grid; gap: 20px; padding: 20px 0; }
.topic-reader-body h2 { font-size: 15.5px; font-weight: 600; margin-bottom: 10px; }
.topic-conclusion-text { font-size: 15px; line-height: 1.8; white-space: pre-wrap; }
.topic-callout {
  display: flex; align-items: flex-start; gap: 12px; padding: 14px 18px;
  border-radius: 14px; background: var(--soft); border: 1px solid var(--accent-line); color: var(--accent-text);
}
.topic-callout strong { display: block; font-size: 14.5px; margin-bottom: 4px; }
.topic-callout p { font-size: 12.5px; opacity: .9; }
.stale-banner {
  display: flex; align-items: flex-start; gap: 12px; padding: 14px 18px;
  border-radius: 14px; background: var(--warning-soft); border: 1px solid var(--warning-line); color: var(--warning);
}
.stale-banner strong { display: block; font-size: 13.5px; margin-bottom: 4px; }
.stale-banner p { font-size: 12.5px; }
.topic-key-memories { display: grid; }
.key-memory-row {
  display: flex; align-items: center; gap: 14px; padding: 14px 8px;
  border: 0; border-bottom: 1px solid var(--line); background: transparent; text-align: left;
}
.key-memory-row:hover { background: var(--side); }
.row-num { font-size: 12px; font-weight: 600; color: var(--muted); }
.key-memory-row strong { display: block; font-size: 14.5px; font-weight: 600; }
.key-memory-row small { display: block; font-size: 12px; color: var(--muted); margin-top: 3px; }
.key-memory-row > svg { margin-left: auto; color: var(--accent-text); flex-shrink: 0; }
.topic-reader-footer {
  margin-top: auto; padding-top: 16px; border-top: 1px solid var(--line);
  display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap;
}
.topic-reader-footer span { font-size: 12.5px; color: var(--muted); }
.topic-reader-empty {
  margin: auto; max-width: 420px; display: grid; gap: 12px; justify-items: start;
}
.topic-reader-empty > svg { color: var(--accent-text); }
.topic-reader-empty p { font-size: 13.5px; line-height: 1.7; color: var(--muted); }

.status-pill {
  display: inline-block; padding: 3px 10px; border-radius: 999px; font-size: 12px; font-weight: 550;
  border: 1px solid var(--line); background: var(--side); color: var(--muted);
}
.status-pill.blue { background: var(--soft); border-color: var(--accent-line); color: var(--accent-text); }
.status-pill.green { background: color-mix(in srgb, var(--bg), var(--success) 10%); border-color: color-mix(in srgb, var(--line), var(--success) 35%); color: var(--success); }
.status-pill.amber { background: var(--warning-soft); border-color: var(--warning-line); color: var(--warning); }

.topic-evidence-view { flex: 1; min-height: 0; overflow-y: auto; display: grid; gap: 18px; align-content: start; }
.evidence-page-head { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.evidence-page-head h1 { font-size: var(--font-size-page); font-weight: 650; }
.evidence-page-head p { margin-top: 4px; color: var(--muted); font-size: 13px; }
.evidence-grid { display: grid; grid-template-columns: minmax(0, 1.8fr) minmax(280px, 1fr); gap: 16px; align-items: start; }
.evidence-main, .evidence-aside { padding: 24px; border-radius: var(--radius-shell); border: 1px solid var(--line); background: var(--bg); display: grid; gap: 16px; }
.evidence-section-head { display: flex; align-items: center; gap: 10px; }
.evidence-section-head h2 { font-size: 16px; font-weight: 600; }
.evidence-section-head .status-pill { margin-left: auto; }
.rev-pill { padding: 2px 9px; border-radius: 999px; background: var(--side); border: 1px solid var(--line); font-size: 12px; color: var(--muted); }
.evidence-conclusion { font-size: 15px; line-height: 1.75; }
.evidence-list-heading { font-size: 15px; font-weight: 600; margin-top: 4px; }
.evidence-member-list { display: grid; gap: 10px; }
.evidence-member-card {
  display: flex; align-items: flex-start; justify-content: space-between; gap: 12px; text-align: left;
  padding: 14px 16px; border: 1px solid var(--line); border-radius: 13px; background: var(--bg);
}
.evidence-member-card.selected { border-color: var(--accent); background: var(--soft); }
.evidence-member-card strong { display: block; font-size: 14.5px; margin-bottom: 5px; }
.evidence-member-card p { font-size: 12.5px; color: var(--muted); }
.evidence-main-footer { padding-top: 14px; border-top: 1px solid var(--line); display: flex; justify-content: flex-end; }
.aside-head { display: flex; align-items: center; justify-content: space-between; }
.aside-head h2 { font-size: 16px; font-weight: 600; }
.aside-meta { font-size: 12.5px; color: var(--muted); }
.aside-quote {
  margin: 0; padding: 14px 16px; border-radius: 12px; border: 1px solid var(--line);
  border-left: 3px solid var(--accent); background: var(--bg); font-size: 14px; line-height: 1.65; white-space: pre-wrap;
}
.aside-linked { display: grid; gap: 4px; }
.aside-linked span { font-size: 12px; color: var(--muted); }
.aside-linked strong { font-size: 14px; color: var(--accent-text); }
.aside-open-btn { width: 100%; }
.aside-revision-dl { margin: 0; padding-top: 14px; border-top: 1px solid var(--line); display: grid; gap: 12px; }
.aside-revision-dl > div { display: flex; justify-content: space-between; font-size: 12.5px; }
.aside-revision-dl dt { color: var(--muted); }
.aside-revision-dl dd { margin: 0; font-weight: 550; }
.aside-empty { font-size: 13px; color: var(--muted); }
.evidence-quotes { display: grid; gap: 12px; }
.evidence-quote-card { padding: 14px; border: 1px solid var(--line); border-radius: 12px; background: var(--side); display: grid; gap: 8px; }
.evidence-quote-card small { font-size: 12px; color: var(--muted); }
.evidence-quote-card blockquote { margin: 0; border-left: 3px solid var(--accent); padding-left: 12px; font-size: 13.5px; line-height: 1.6; }
.topic-member-picker {
  max-height: 180px; overflow-y: auto; border: 1px solid var(--line); border-radius: 10px;
  padding: 8px; display: grid; gap: 6px;
}
.topic-member-picker label { display: flex; align-items: center; gap: 8px; font-size: 13px; color: var(--fg); cursor: pointer; }
.topic-member-picker input { accent-color: var(--accent); }

@media (max-width: 960px) {
  .topic-workbench-split, .evidence-grid { grid-template-columns: 1fr; }
}
</style>
