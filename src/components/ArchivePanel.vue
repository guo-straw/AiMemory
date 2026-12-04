<script setup lang="ts">
import { computed, ref } from 'vue';
import { Activity, Archive, Clock3, GitBranch, RefreshCw } from 'lucide-vue-next';
import type { ArchiveStatus, ArchiveTurn, ArchiveSource, MemorySummary } from '../types';
import { clientLabel } from '../usage';

const props = defineProps<{
  status: ArchiveStatus | null;
  memories: MemorySummary[];
  readError: string;
  retrying: boolean;
  embedded?: boolean;
  archiveSources?: ArchiveSource[];
}>();
const emit = defineEmits<{ retry: []; settings: []; openMemory: [id: string] }>();

type TurnFilter = 'all' | 'assistant' | 'cli' | 'api';
const turnFilter = ref<TurnFilter>('all');

const archiveSourceLabel = computed(() =>
  props.archiveSources === undefined ? 'Codex' : props.archiveSources.map(clientLabel).join('、') || '未选择来源',
);

const chatTotalTokens = computed(() => (props.status?.chatInputTokens ?? 0) + (props.status?.chatOutputTokens ?? 0));
const embeddingTokens = computed(() => props.status?.embeddingInputTokens ?? 0);
const cliTotalTokens = computed(() => (props.status?.cliInputTokens ?? 0) + (props.status?.cliOutputTokens ?? 0));
const hasFailure = computed(() =>
  (props.status?.failedEmbeddings ?? 0) > 0 || props.status?.recentTurns.some(turn => turn.status === 'failed'),
);
const memoryTitles = computed(() => new Map(props.memories.map(memory => [memory.id, memory.title])));
const failedMemories = computed(() => props.status?.failedEmbeddingDetails ?? []);

const statusLabels: Record<ArchiveTurn['status'], string> = {
  pending: '等待提取',
  extracting: '正在提取',
  saved: '正文已保存',
  failed: '处理失败',
  skipped: '已跳过',
  unassigned: '待关联项目',
  cli_extracting: '正在整理',
};

function resolvedArchiveSource(turn: ArchiveTurn): 'assistant' | 'cli' | 'api' | null {
  if (turn.archiveSource === 'assistant' || turn.archiveSource === 'cli' || turn.archiveSource === 'api') {
    return turn.archiveSource;
  }
  if (turn.chatInputTokens > 0 || turn.chatOutputTokens > 0 || (turn.chatLatencyMs !== null && turn.chatLatencyMs > 0)) {
    return 'api';
  }
  return null;
}

function turnSourceBadge(turn: ArchiveTurn): { label: string; tone: 'ok' | 'blue' | 'warn' | 'muted' } {
  const src = resolvedArchiveSource(turn);
  if (src === 'assistant') return { label: '助手写回', tone: 'ok' };
  if (src === 'cli') return { label: 'Codex CLI', tone: 'blue' };
  if (src === 'api') return { label: 'API 补归档', tone: 'warn' };
  if (turn.status === 'failed') return { label: '处理失败', tone: 'warn' };
  if (turn.status === 'unassigned') return { label: '待关联项目', tone: 'warn' };
  if (turn.status === 'skipped') return { label: '已跳过', tone: 'muted' };
  return { label: statusLabels[turn.status], tone: 'muted' };
}

const recentTurns = computed(() => props.status?.recentTurns ?? []);
const assistantTurnCount = computed(() => props.status?.assistantTurns ?? recentTurns.value.filter(t => resolvedArchiveSource(t) === 'assistant').length);
const cliTurnCount = computed(() => props.status?.cliTurns ?? recentTurns.value.filter(t => resolvedArchiveSource(t) === 'cli').length);
const apiTurnCount = computed(() => props.status?.apiTurns ?? recentTurns.value.filter(t => resolvedArchiveSource(t) === 'api').length);

const filteredTurns = computed(() => {
  if (turnFilter.value === 'all') return recentTurns.value;
  return recentTurns.value.filter(t => resolvedArchiveSource(t) === turnFilter.value);
});

const dailyBars = computed(() => {
  const days: { key: string; label: string; input: number; output: number }[] = [];
  const weekday = ['周日', '周一', '周二', '周三', '周四', '周五', '周六'];
  const today = new Date();
  today.setHours(0, 0, 0, 0);
  const byKey = new Map<string, { input: number; output: number }>();

  for (let offset = 6; offset >= 0; offset--) {
    const date = new Date(today);
    date.setDate(today.getDate() - offset);
    const key = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}-${String(date.getDate()).padStart(2, '0')}`;
    const item = { key, label: offset === 0 ? '今天' : weekday[date.getDay()], input: 0, output: 0 };
    days.push(item);
    byKey.set(key, item);
  }

  for (const turn of recentTurns.value) {
    if (resolvedArchiveSource(turn) !== 'api') continue;
    const d = new Date(turn.completedAt);
    if (Number.isNaN(d.getTime())) continue;
    const key = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
    const bucket = byKey.get(key);
    if (bucket) {
      bucket.input += turn.chatInputTokens;
      bucket.output += turn.chatOutputTokens;
    }
  }

  const maxTotal = Math.max(1000, ...days.map(d => d.input + d.output));
  return { days, maxTotal };
});

function number(value: number) {
  return value.toLocaleString('zh-CN');
}
function compactAxis(value: number) {
  return value >= 1000 ? `${(value / 1000).toFixed(value % 1000 === 0 ? 0 : 1)}k` : String(value);
}
function dateTime(value: string) {
  return new Date(value).toLocaleString('zh-CN', { hour12: false });
}
function duration(value: number | null) {
  return value === null ? '—' : value < 1000 ? `${value} ms` : `${(value / 1000).toFixed(2)} s`;
}
</script>

<template>
  <section v-if="readError" class="archive-page" data-testid="archive-page">
    <h1 v-if="!embedded">记忆归档</h1>
    <p class="archive-error" role="alert">读取归档状态失败。{{ readError }}</p>
  </section>
  <section v-else class="archive-page" data-testid="archive-page">
    <div class="page-heading">
      <div v-if="!embedded">
        <h1>记忆归档</h1>
      </div>
      <div class="archive-page-actions">
        <button v-if="hasFailure" class="button" :disabled="retrying" @click="emit('retry')" data-testid="retry-archive">
          <RefreshCw :size="14" :class="{ spinning: retrying }" />{{ retrying ? '正在重试…' : '重试失败任务' }}
        </button>
        <button class="button" @click="emit('settings')">归档设置</button>
      </div>
    </div>

    <div class="archive-state-line">
      <span :class="{ enabled: status?.enabled }">
        <i />{{ !status ? '正在读取归档状态…' : status.enabled ? '自动归档已启用' : '自动归档已暂停' }}
      </span>
      <span data-testid="archive-sources">归档来源：{{ archiveSourceLabel }}</span>
      <span v-if="status?.startedAt">{{ dateTime(status.startedAt) }} 起</span>
      <span v-if="status?.scanning" class="scan-state">
        <RefreshCw :size="13" class="spinning" />正在检查新轮次
      </span>
    </div>

    <div class="archive-metrics archive-metrics-4 glass-surface">
      <div>
        <span>助手已采用</span>
        <strong data-testid="assistant-turns">{{ number(assistantTurnCount) }}<small>轮</small></strong>
        <p data-testid="processed-turns">已处理 {{ number(status?.processedTurns ?? 0) }} 轮 · 已归档 <span data-testid="written-memories">{{ number(status?.writtenMemories ?? 0) }}</span> 条</p>
      </div>
      <div>
        <span>API 补归档</span>
        <strong data-testid="api-turns">{{ number(apiTurnCount) }}<small>轮</small></strong>
        <p>{{ number(status?.apiRequests ?? 0) }} 次 API 请求</p>
        <p data-testid="pending-embeddings">等待向量索引 {{ number(status?.pendingEmbeddings ?? 0) }} 条<template v-if="status?.failedEmbeddings"> · <span class="metric-warn">{{ status.failedEmbeddings }} 条失败</span></template></p>
      </div>
      <div>
        <span>归档 API tokens</span>
        <strong>{{ number(chatTotalTokens) }}</strong>
        <p>输入 {{ number(status?.chatInputTokens ?? 0) }} · 输出 {{ number(status?.chatOutputTokens ?? 0) }}</p>
      </div>
      <div>
        <span>在线向量 tokens</span>
        <strong>{{ number(embeddingTokens) }}</strong>
        <p>记忆 {{ number(status?.memoryEmbeddingRequests ?? 0) }} 次 · {{ number(status?.memoryEmbeddingInputTokens ?? 0) }} tokens<template v-if="status?.memoryEmbeddingUsageIncomplete">（部分未知）</template></p>
        <p>查询 {{ number(status?.queryEmbeddingRequests ?? 0) }} 次 · {{ number(status?.queryEmbeddingInputTokens ?? 0) }} tokens<template v-if="status?.queryEmbeddingUsageIncomplete">（部分未知）</template></p>
        <p>分项自升级后统计</p>
      </div>
    </div>

    <div v-if="status?.lastError" class="archive-error" role="alert">
      <span>{{ status.lastError }}</span>
      <button class="button" @click="emit('settings')">检查设置</button>
    </div>

    <section v-if="status?.failedEmbeddings" class="archive-index-failures" data-testid="failed-memory-indexes">
      <h2>{{ status.failedEmbeddings }} 条记忆索引生成失败</h2>
      <p>以下为已保存记忆的索引任务，已跳过的轮次不会生成索引。</p>
      <ul>
        <li v-for="memory in failedMemories" :key="memory.memoryId">
          <button type="button" class="text-button" @click="emit('openMemory', memory.memoryId)" :data-failed-memory-id="memory.memoryId">{{ memoryTitles.get(memory.memoryId) ?? memory.memoryId }}</button>
          <p>{{ memory.error ?? '未记录失败原因' }}</p>
        </li>
      </ul>
      <p v-if="status.failedEmbeddings > failedMemories.length">显示前 {{ failedMemories.length }} 条失败记录。</p>
    </section>

    <div class="archive-detail-grid archive-detail-split">
      <section class="usage-panel glass-surface">
        <header class="usage-chart-header">
          <div>
            <Activity :size="18" />
            <h2>近 7 天归档 API 用量</h2>
          </div>
          <div class="usage-chart-legend">
            <span><i class="swatch-input" />输入</span>
            <span><i class="swatch-output" />输出</span>
          </div>
        </header>
        <div class="stacked-chart">
          <div class="stacked-y-axis">
            <span>{{ compactAxis(dailyBars.maxTotal) }}</span>
            <span>{{ compactAxis(Math.round(dailyBars.maxTotal / 2)) }}</span>
            <span>0</span>
          </div>
          <div class="stacked-bars">
            <div
              v-for="day in dailyBars.days"
              :key="day.key"
              class="stacked-col"
              :title="`${day.key}：输入 ${number(day.input)} · 输出 ${number(day.output)}`"
            >
              <div class="stacked-track">
                <div
                  class="stacked-bar"
                  :style="{ height: `${Math.round(((day.input + day.output) / dailyBars.maxTotal) * 100)}%` }"
                >
                  <span
                    class="bar-in"
                    :style="{ height: day.input + day.output ? `${Math.round((day.input / (day.input + day.output)) * 100)}%` : '0%' }"
                  />
                  <span
                    class="bar-out"
                    :style="{ height: day.input + day.output ? `${Math.round((day.output / (day.input + day.output)) * 100)}%` : '0%' }"
                  />
                </div>
              </div>
              <small>{{ day.label }}</small>
            </div>
          </div>
        </div>
      </section>

      <section class="usage-panel glass-surface cli-usage-card" data-testid="codex-cli-usage-card">
        <header>
          <h2>Codex CLI 用量</h2>
        </header>
        <div class="usage-total">
          <strong>{{ status?.cliUsageIncomplete && !cliTotalTokens ? '未知' : number(cliTotalTokens) }}</strong>
          <span>{{ status?.cliUsageIncomplete ? (cliTotalTokens ? '已知 tokens' : '') : 'tokens' }}</span>
        </div>
        <p class="usage-subnote">
          {{ number(cliTurnCount) }} 轮归档 · {{ number(status?.cliRequests ?? 0) }} 次 CLI 请求
          <template v-if="cliTotalTokens">（输入 {{ number(status?.cliInputTokens ?? 0) }} · 输出 {{ number(status?.cliOutputTokens ?? 0) }}）</template>
        </p>
        <div class="usage-unknown-row">
          <span>助手额外 tokens</span>
          <strong>未知</strong>
        </div>
        <p v-if="status?.cliUsageIncomplete" class="usage-footnote">部分 Codex CLI 请求未返回完整用量</p>
        <div class="usage-unknown-row">
          <span>模型连接测试 · {{ number(status?.testRequests ?? 0) }} 次</span>
          <strong>{{ status?.testUsageIncomplete && !(status?.testInputTokens || status?.testOutputTokens) ? '未知' : number((status?.testInputTokens ?? 0) + (status?.testOutputTokens ?? 0)) + ' tokens' }}</strong>
        </div>
        <p v-if="status?.testUsageIncomplete" class="usage-footnote">部分测试未返回完整用量</p>
      </section>
    </div>

    <section class="archive-log glass-surface">
      <header class="archive-log-header">
        <h2>最近归档</h2>
        <div class="turn-filter-tabs" role="tablist" aria-label="归档来源筛选">
          <button
            v-for="item in [
              { id: 'all', label: '全部' },
              { id: 'assistant', label: '助手写回' },
              { id: 'cli', label: 'Codex CLI' },
              { id: 'api', label: 'API 补归档' },
            ] as const"
            :key="item.id"
            type="button"
            role="tab"
            :aria-selected="turnFilter === item.id"
            :class="{ active: turnFilter === item.id }"
            @click="turnFilter = item.id"
          >{{ item.label }}</button>
        </div>
      </header>
      <div v-if="filteredTurns.length" class="archive-table-scroll">
        <table>
          <thead>
            <tr>
              <th>完成时间</th>
              <th>仓库 / 客户端</th>
              <th>归档来源</th>
              <th>结果</th>
              <th>聊天 / 向量</th>
            </tr>
          </thead>
          <tbody>
            <template v-for="turn in filteredTurns" :key="turn.sourceId">
              <tr :data-source-id="turn.sourceId" :data-client="turn.client ?? 'codex'">
                <td><Clock3 :size="13" />{{ dateTime(turn.completedAt) }}</td>
                <td class="archive-source">
                  <span><GitBranch :size="14" />{{ turn.repository }}</span>
                  <small :title="`${clientLabel(turn.client)} · ${turn.sessionId} · ${turn.turnId}`">{{ clientLabel(turn.client) }} · {{ turn.sessionId.slice(0, 8) }} · {{ turn.turnId }}</small>
                </td>
                <td>
                  <span class="source-pill" :class="turnSourceBadge(turn).tone">{{ turnSourceBadge(turn).label }}</span>
                  <small v-if="turn.fallbackReason || turn.cliFallback" class="fallback-reason-text">{{ turn.fallbackReason === 'missing_submission' ? '助手未提交' : turn.fallbackReason === 'invalid_submission' ? '助手提交无效' : turn.fallbackReason }}{{ turn.cliFallback ? ' · CLI 失败后使用 API' : '' }}</small>
                </td>
                <td>
                  <span class="archive-turn-status" :class="turn.status">
                    {{ turn.status === 'saved' ? (turn.memoryCount === 0 ? '无需归档' : `已保存 ${turn.memoryCount} 条`) : statusLabels[turn.status] }}
                  </span>
                </td>
                <td class="archive-latency">
                  <span>{{ resolvedArchiveSource(turn) === 'api' ? `1 次 · ${number(turn.chatInputTokens + turn.chatOutputTokens)} tok · ${duration(turn.chatLatencyMs)}` : '0 次聊天 API' }}</span>
                  <small>
                    {{ turn.usageIncomplete && !turn.embeddingInputTokens ? '向量用量未知' : `向量 ${number(turn.embeddingInputTokens)} tok · ${duration(turn.embeddingLatencyMs)}` }}
                  </small>
                </td>
              </tr>
              <tr v-if="turn.error" :class="turn.status === 'skipped' ? 'turn-skip-row' : 'turn-error-row'">
                <td colspan="5">{{ turn.status === 'skipped' ? '跳过原因：' : '' }}{{ turn.error }}</td>
              </tr>
            </template>
          </tbody>
        </table>
      </div>
      <div v-else class="archive-log-empty">
        <Archive :size="26" />
        <h3>{{ recentTurns.length ? '当前筛选下暂无记录' : '暂无归档记录' }}</h3>
        <button v-if="!status?.enabled && !recentTurns.length" class="button" @click="emit('settings')">配置自动归档</button>
      </div>
    </section>
  </section>
</template>

<style scoped>
.archive-page-actions { display: flex; flex-wrap: wrap; align-items: center; gap: 10px; }
.archive-metrics-4 { grid-template-columns: repeat(4, minmax(0, 1fr)); }
.metric-warn { color: var(--danger) !important; }
.archive-index-failures { padding: 18px 22px; margin-top: 22px; border: 1px solid var(--line); border-radius: 10px; }
.archive-index-failures h2 { color: var(--danger); font-size: 14px; font-weight: 600; }
.archive-index-failures p { color: var(--muted); font-size: 12px; line-height: 1.7; margin-top: 7px; overflow-wrap: anywhere; }
.archive-index-failures ul { margin: 12px 0 0; padding: 0; list-style: none; }
.archive-index-failures li + li { margin-top: 12px; padding-top: 12px; border-top: 1px solid var(--line); }
.archive-index-failures .text-button { padding: 0; text-align: left; font-size: 13px; }
.archive-detail-split { grid-template-columns: minmax(0, 1.5fr) minmax(260px, 1fr); }
.usage-chart-header { display: flex; align-items: center; justify-content: space-between; gap: 12px; flex-wrap: wrap; }
.usage-chart-header > div:first-child { display: flex; align-items: center; gap: 9px; }
.usage-chart-header > div:first-child > svg { color: var(--muted); }
.usage-chart-legend { display: flex; align-items: center; gap: 14px; font-size: 12px; color: var(--muted); }
.usage-chart-legend span { display: inline-flex; align-items: center; gap: 6px; }
.usage-chart-legend i { width: 10px; height: 10px; border-radius: 3px; }
.swatch-input { background: color-mix(in srgb, var(--accent) 45%, #fff); }
.swatch-output { background: var(--accent); }
.stacked-chart { display: flex; gap: 12px; margin-top: 20px; height: 150px; }
.stacked-y-axis { display: flex; flex-direction: column; justify-content: space-between; padding-bottom: 22px; font-size: 11px; color: var(--faint); text-align: right; min-width: 28px; }
.stacked-bars { flex: 1; display: grid; grid-template-columns: repeat(7, minmax(0, 1fr)); gap: 10px; }
.stacked-col { display: flex; flex-direction: column; align-items: center; gap: 6px; min-width: 0; }
.stacked-track {
  flex: 1; width: 100%; display: flex; align-items: flex-end; justify-content: center;
  border-bottom: 1px solid var(--line);
}
.stacked-bar {
  width: min(28px, 72%); min-height: 2px; border-radius: 5px 5px 0 0; overflow: hidden;
  display: flex; flex-direction: column;
}
.bar-in { background: color-mix(in srgb, var(--accent) 45%, #fff); width: 100%; }
.bar-out { background: var(--accent); width: 100%; }
.stacked-col small { font-size: 11px; color: var(--muted); white-space: nowrap; }
.cli-usage-card { display: flex; flex-direction: column; }
.usage-subnote { margin-top: 10px; font-size: 12.5px; color: var(--muted); line-height: 1.5; }
.usage-unknown-row {
  margin-top: auto; padding-top: 16px; border-top: 1px solid var(--line);
  display: flex; align-items: center; justify-content: space-between; font-size: 12.5px; color: var(--muted);
}
.usage-unknown-row strong { color: var(--fg); font-weight: 600; }
.archive-log-header { flex-wrap: wrap; }
.turn-filter-tabs { display: flex; align-items: center; gap: 18px; flex-wrap: wrap; }
.turn-filter-tabs button {
  position: relative; border: 0; background: transparent; padding: 6px 0;
  color: var(--muted); font-size: 12.5px; font-weight: 500;
}
.turn-filter-tabs button.active { color: var(--accent-text); font-weight: 600; }
.turn-filter-tabs button.active::after {
  content: ''; position: absolute; left: 0; right: 0; bottom: 0; height: 2px; background: var(--accent); border-radius: 2px;
}
.source-pill {
  display: inline-block; padding: 3px 10px; border-radius: 999px; font-size: 11.5px; font-weight: 550;
  background: var(--side); border: 1px solid var(--line); color: var(--muted);
}
.source-pill.ok {
  background: color-mix(in srgb, var(--bg), var(--success) 10%);
  border-color: color-mix(in srgb, var(--line), var(--success) 35%);
  color: var(--success);
}
.source-pill.blue {
  background: var(--soft);
  border-color: var(--accent-line);
  color: var(--accent-text);
}
.source-pill.warn {
  background: var(--warning-soft);
  border-color: var(--warning-line);
  color: var(--warning);
}
.fallback-reason-text { display: block; margin-top: 4px; font-size: 11px; color: var(--muted); }
.archive-log .turn-skip-row td { padding-top: 0; border-top: 0; color: var(--muted); white-space: normal; overflow-wrap: anywhere; font-size: 11px; }
@media (max-width: 1050px) {
  .archive-metrics-4 { grid-template-columns: repeat(2, minmax(0, 1fr)); gap: 16px 0; }
  .archive-detail-split { grid-template-columns: 1fr; }
}
@media (max-width: 700px) {
  .archive-metrics-4 { grid-template-columns: 1fr; }
}
</style>
