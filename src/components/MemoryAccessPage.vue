<script setup lang="ts">
import { computed, onBeforeUnmount, onMounted, ref, shallowRef, watch } from 'vue';
import { ArrowLeft, ArrowRight, ChevronRight, ListTree, RefreshCw } from 'lucide-vue-next';
import { memoryAccessHistory } from '../api';
import type { MemoryAccess, MemoryAccessTool } from '../types';
import AppSelect from './AppSelect.vue';

const props = defineProps<{ codexDirectory?: string }>();
const calls = shallowRef<MemoryAccess[]>([]);
const loading = ref(true);
const error = ref('');
const tool = ref('');
const session = ref('');
const page = ref(1);
const pageSize = 20;
const toolLabels: Record<MemoryAccessTool, string> = {
  search_memories: '搜索记忆',
  list_memory_sections: '查看章节',
  read_memory: '读取记忆',
};
const tools = [{ value: '', label: '全部操作' }, ...Object.entries(toolLabels).map(([value, label]) => ({ value, label }))];
const sessions = computed(() => [
  { value: '', label: '全部会话' },
  ...Array.from(new Set(calls.value.map(call => call.sessionId)), value => ({ value, label: value })),
]);
const filtered = computed(() => calls.value.filter(call =>
  (!tool.value || call.tool === tool.value) && (!session.value || call.sessionId === session.value)));
const pageCount = computed(() => Math.max(1, Math.ceil(filtered.value.length / pageSize)));
const rows = computed(() => filtered.value.slice((page.value - 1) * pageSize, page.value * pageSize));
const date = new Intl.DateTimeFormat('zh-CN', {
  year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23',
});
let pending = false;
let timer: ReturnType<typeof setInterval>;

async function refresh(quiet = false) {
  if (pending) return;
  pending = true;
  if (!quiet) loading.value = true;
  try {
    calls.value = await memoryAccessHistory();
    error.value = '';
  } catch (reason) {
    error.value = String(reason);
  } finally {
    loading.value = false;
    pending = false;
  }
}

function outcome(call: MemoryAccess) {
  if (call.status === 'cancelled') return '已取消';
  if (call.error || call.result?.isError || call.status === 'failed') return '失败';
  return '已返回';
}

function recordTitle(call: MemoryAccess) {
  const data = call.result?.structuredContent;
  return String(call.arguments?.query ?? data?.title ?? call.arguments?.groupOf ?? call.arguments?.id ?? toolLabels[call.tool]);
}

watch([tool, session], () => { page.value = 1; });
watch(sessions, options => {
  if (!options.some(option => option.value === session.value)) session.value = '';
});
watch(pageCount, count => { page.value = Math.min(page.value, count); });
watch(() => props.codexDirectory, () => { void refresh(); });
onMounted(() => {
  void refresh();
  timer = setInterval(() => { if (!document.hidden) void refresh(true); }, 5000);
});
onBeforeUnmount(() => { clearInterval(timer); });
</script>

<template>
  <section class="memory-access-page">
    <header class="access-heading">
      <div><h1>记忆访问</h1><p>查看 Codex 查询了哪些记忆，以及知迹当时返回的内容。</p></div>
      <button class="button" :disabled="loading" @click="refresh()"><RefreshCw :size="15" :class="{ spinning: loading }" />刷新记录</button>
    </header>

    <section class="access-panel glass-surface" aria-label="Codex 记忆访问记录" :aria-busy="loading">
      <div class="access-toolbar">
        <div class="access-filters">
          <AppSelect v-model="tool" :options="tools" aria-label="筛选操作" />
          <AppSelect v-model="session" :options="sessions" aria-label="筛选 Codex 会话" />
        </div>
        <span v-if="!loading || calls.length">{{ filtered.length }} 条记录</span>
      </div>
      <p v-if="error" class="inline-error access-message" role="alert">{{ error }}</p>
      <p v-else-if="loading && !calls.length" class="access-message" role="status">正在读取本地 Codex 记录…</p>
      <div v-else-if="!rows.length" class="access-empty">
        <ListTree :size="25" aria-hidden="true" />
        <strong>{{ calls.length ? '没有符合筛选条件的记录' : '暂无记忆访问记录' }}</strong>
        <p v-if="!calls.length">Codex 调用知迹 MCP 后，查询和返回内容会显示在这里。</p>
      </div>

      <details v-for="call in rows" :key="call.id" class="access-record">
        <summary>
          <ChevronRight class="access-chevron" :size="16" aria-hidden="true" />
          <div class="access-record-title">
            <strong :title="recordTitle(call)">{{ recordTitle(call) }}</strong>
            <span>{{ toolLabels[call.tool] }} · {{ call.result?.structuredContent?.repository ?? 'Codex' }}</span>
          </div>
          <span class="access-outcome" :class="{ failed: outcome(call) === '失败' }">{{ outcome(call) }}</span>
          <time :datetime="call.timestamp">{{ date.format(new Date(call.timestamp)).replaceAll('/', '-') }}</time>
        </summary>
        <div class="access-detail">
          <dl class="access-call-info">
            <div><dt>Codex 会话</dt><dd>{{ call.sessionId }}</dd></div>
            <div><dt>MCP 工具</dt><dd>{{ call.server }} / {{ call.tool }}</dd></div>
          </dl>
          <details class="access-payload">
            <summary>请求参数</summary>
            <pre>{{ JSON.stringify(call.arguments ?? {}, null, 2) }}</pre>
          </details>
          <h3>{{ call.error ? '调用错误' : 'MCP 响应' }}</h3>
          <template v-if="call.result?.structuredContent?.results">
            <ul v-if="call.result.structuredContent.results.length" class="access-hits">
              <li v-for="hit in call.result.structuredContent.results" :key="hit.id">
                <strong>{{ hit.title }}</strong>
                <p>{{ hit.summary }}</p>
              </li>
            </ul>
            <p v-else class="muted">没有返回匹配的记忆。</p>
          </template>
          <pre v-else-if="typeof call.result?.structuredContent?.markdown === 'string'">{{ call.result.structuredContent.markdown }}</pre>
          <ul v-else-if="call.result?.structuredContent?.sections?.length" class="access-sections">
            <li v-for="section in call.result.structuredContent.sections" :key="section.id">{{ section.title }}</li>
          </ul>
          <pre v-else-if="call.result || call.error">{{ JSON.stringify(call.result?.structuredContent ?? call.result ?? call.error, null, 2) }}</pre>
          <p v-else class="muted">本地记录中无响应内容。</p>
          <details v-if="call.result?.structuredContent" class="access-payload">
            <summary>原始响应</summary>
            <pre>{{ JSON.stringify(call.result, null, 2) }}</pre>
          </details>
        </div>
      </details>

      <footer v-if="pageCount > 1" class="access-pagination">
        <button class="icon-button" aria-label="上一页" :disabled="page <= 1" @click="page--"><ArrowLeft :size="16" /></button>
        <span>{{ page }} / {{ pageCount }}</span>
        <button class="icon-button" aria-label="下一页" :disabled="page >= pageCount" @click="page++"><ArrowRight :size="16" /></button>
      </footer>
    </section>
  </section>
</template>

<style scoped>
.memory-access-page { flex: 1; min-height: 0; overflow: auto; padding: 26px 36px 36px; }
.access-heading { display: flex; justify-content: space-between; align-items: flex-start; flex-wrap: wrap; gap: 12px 20px; margin-bottom: 22px; }
h1 { font-size: 24px; font-weight: 650; letter-spacing: -.4px; }
.access-heading p { margin-top: 6px; color: var(--muted); line-height: 1.6; }
.access-panel { border-radius: var(--radius-panel); padding: 0 20px; }
.access-toolbar { min-height: 65px; display: flex; justify-content: space-between; align-items: center; gap: 8px; flex-wrap: wrap; padding: 12px 0; color: var(--muted); }
.access-filters { min-width: 0; display: flex; flex-wrap: wrap; gap: 8px; }
.access-filters :deep(.app-select) { width: 130px; }
.access-filters :deep(.app-select + .app-select) { width: 232px; max-width: 100%; }
.access-message:not(.inline-error), .access-empty { padding: 24px 4px; overflow-wrap: anywhere; }
.access-empty { display: grid; justify-items: center; gap: 10px; padding: 46px 12px; border-top: 1px solid var(--line); text-align: center; color: var(--muted); }
.access-empty strong { color: var(--fg); font-size: 15px; }
.access-record { border-top: 1px solid var(--line); }
.access-record > summary { list-style: none; cursor: pointer; display: grid; grid-template-columns: auto minmax(0, 1fr) auto auto; align-items: center; gap: 14px; min-height: 62px; padding: 10px 7px; border-radius: var(--radius-control); }
.access-record > summary::-webkit-details-marker { display: none; }
.access-record > summary:hover { background: var(--glass-hover); }
.access-record[open] .access-chevron { transform: rotate(90deg); }
.access-record-title { display: grid; gap: 4px; min-width: 0; }
.access-record-title strong { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; font-size: 14px; font-weight: 600; }
.access-record-title span, time, .access-call-info dt { color: var(--muted); font-size: 12px; }
.access-outcome { color: var(--success); font-size: 12px; white-space: nowrap; }
.access-outcome.failed { color: var(--danger); }
.access-detail { display: grid; gap: 12px; padding: 2px 7px 18px 37px; }
.access-detail h3 { font-size: 13px; }
.access-call-info { display: grid; gap: 6px; margin: 0; }
.access-call-info > div { display: grid; grid-template-columns: 72px minmax(0, 1fr); gap: 8px; }
.access-call-info dd { margin: 0; overflow-wrap: anywhere; }
.access-hits { display: grid; gap: 8px; list-style: none; margin: 0; padding: 0; }
.access-hits li { padding: 10px 12px; background: var(--surface); border: 1px solid var(--line); border-radius: var(--radius-control); overflow-wrap: anywhere; }
.access-hits p { color: var(--muted); line-height: 1.6; margin-top: 4px; }
.access-sections { display: grid; gap: 5px; padding-left: 20px; margin: 0; }
.access-payload > summary { width: fit-content; cursor: pointer; color: var(--accent-text); }
.access-payload pre { margin-top: 8px; }
pre { margin: 0; max-height: 360px; overflow: auto; padding: 12px; border: 1px solid var(--line); border-radius: var(--radius-control); background: var(--surface); white-space: pre-wrap; overflow-wrap: anywhere; font: 12px/1.65 Menlo, Consolas, monospace; }
.access-pagination { display: flex; align-items: center; justify-content: flex-end; gap: 10px; padding: 10px 0; border-top: 1px solid var(--line); color: var(--muted); }
@media (max-width: 850px) {
  .memory-access-page { padding: 20px 16px; }
  .access-panel { padding: 0 12px; }
  .access-record > summary { grid-template-columns: auto minmax(0, 1fr) auto; gap: 5px 8px; }
  .access-record time { grid-column: 2 / -1; }
  .access-detail { padding-left: 12px; }
}
</style>
