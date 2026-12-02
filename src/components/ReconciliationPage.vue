<script setup lang="ts">
import { computed, onMounted, ref } from 'vue';
import { ArrowLeft, ArrowRight } from 'lucide-vue-next';
import { applyReconciliation, previewReconciliation } from '../api';
import type { ReconcileCandidate, ReconcileSelection } from '../types';

const props = defineProps<{ repositoryId: string | null }>();
const emit = defineEmits<{ back: []; applied: [count: number] }>();
const candidates = ref<ReconcileCandidate[]>([]);
const checked = ref<Record<string, string>>({});
const loading = ref(false);
const applying = ref(false);
const error = ref('');
const selectedCount = computed(() => Object.keys(checked.value).length);
const date = (value: string | null) => value ? new Date(value).toLocaleString('zh-CN', { hour12: false }) : '未记录';

async function preview() {
  loading.value = true;
  error.value = '';
  try {
    candidates.value = await previewReconciliation(props.repositoryId);
    checked.value = {};
  } catch (cause) {
    error.value = String(cause);
  } finally {
    loading.value = false;
  }
}

function choose(candidate: ReconcileCandidate, enabled: boolean) {
  if (enabled) checked.value[candidate.previousId] = candidate.currentId;
  else delete checked.value[candidate.previousId];
}

async function apply() {
  applying.value = true;
  error.value = '';
  try {
    const choices: ReconcileSelection[] = candidates.value
      .filter(candidate => checked.value[candidate.previousId] === candidate.currentId)
      .map(({ previousId, currentId, previousRevision, currentRevision }) => ({ previousId, currentId, previousRevision, currentRevision }));
    emit('applied', await applyReconciliation(choices));
    await preview();
  } catch (cause) {
    error.value = String(cause);
  } finally {
    applying.value = false;
  }
}

onMounted(preview);
</script>

<template>
  <section class="reconcile-page" data-testid="reconcile-page">
    <button class="text-button" :disabled="applying" @click="emit('back')"><ArrowLeft :size="16" />返回记忆工作台</button>
    <header>
      <div><h1>整理旧记忆</h1><p class="muted">对照结论与原文，选中已被新事项承接的记录。</p></div>
      <button class="button primary" :disabled="!selectedCount || loading || applying" @click="apply">将 {{ selectedCount }} 条标为已被替代</button>
    </header>
    <p v-if="error" class="search-error" role="alert">{{ error }} <button class="text-button" @click="preview">重新预览</button></p>
    <p v-if="loading" role="status">正在查找候选…</p>
    <p v-else-if="!candidates.length && !error" class="muted">当前范围没有待整理候选。</p>
    <article v-for="item in candidates" :key="item.previousId + item.currentId" class="reconcile-item">
      <label class="reconcile-choose"><input type="checkbox" :checked="checked[item.previousId] === item.currentId" :disabled="applying" @change="choose(item, ($event.target as HTMLInputElement).checked)" />确认旧记录由右侧事项承接</label>
      <div class="reconcile-comparison">
        <div>
          <small>旧记录 · {{ date(item.previousAsOf) }}</small>
          <h2>{{ item.previousTitle }}</h2>
          <p>{{ item.previousConclusion }}</p>
          <details><summary>原文依据（{{ item.previousEvidence.length }}）</summary><blockquote v-for="source in item.previousEvidence" :key="source.sourceId">{{ source.quote ?? '原文未定位' }}</blockquote></details>
        </div>
        <ArrowRight :size="18" />
        <div>
          <small>承接记录 · {{ date(item.currentAsOf) }}</small>
          <h2>{{ item.currentTitle }}</h2>
          <p>{{ item.currentConclusion }}</p>
          <details><summary>原文依据（{{ item.currentEvidence.length }}）</summary><blockquote v-for="source in item.currentEvidence" :key="source.sourceId">{{ source.quote ?? '原文未定位' }}</blockquote></details>
        </div>
      </div>
    </article>
  </section>
</template>

<style scoped>
.reconcile-page { padding: clamp(16px, 3vw, 36px); height: 100%; overflow: auto; }
.reconcile-page header { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: 12px; margin: 15px 0 24px; }
.reconcile-page h1 { margin-bottom: 6px; }
.reconcile-item { padding: 15px; margin-top: 12px; border: 1px solid var(--line); border-radius: var(--radius-panel); }
.reconcile-choose { display: flex; align-items: center; gap: 7px; margin-bottom: 10px; }
.reconcile-comparison { display: grid; grid-template-columns: minmax(0, 1fr) auto minmax(0, 1fr); gap: 12px; align-items: start; overflow-wrap: anywhere; }
.reconcile-comparison h2 { font-size: 16px; margin: 5px 0; }
.reconcile-comparison p, blockquote { white-space: pre-wrap; }
.reconcile-comparison small { color: var(--muted); }
details { margin-top: 8px; }
blockquote { margin: 7px 0; padding: 3px 8px; border-inline-start: 2px solid var(--accent); }
@media (max-width: 650px) { .reconcile-comparison { grid-template-columns: 1fr; } .reconcile-comparison svg { transform: rotate(90deg); } }
</style>
