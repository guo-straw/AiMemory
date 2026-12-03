<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref } from 'vue';
import { openUrl } from '@tauri-apps/plugin-opener';
import { ExternalLink, X } from 'lucide-vue-next';
import { providerKeyGuides } from '../model-services';
import type { ServiceProvider } from '../types';

const props = defineProps<{ provider: ServiceProvider }>();
const emit = defineEmits<{ close: [] }>();

const closeButton = ref<HTMLButtonElement>();
const openError = ref('');
const guide = computed(() => providerKeyGuides[props.provider] ?? providerKeyGuides.custom);
let previousFocus: HTMLElement | null = null;

async function openExternal(url: string) {
  openError.value = '';
  try {
    await openUrl(url);
  } catch (error) {
    openError.value = String(error);
  }
}

function onKeydown(event: KeyboardEvent) {
  if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    emit('close');
  }
}

onMounted(() => {
  previousFocus = document.activeElement as HTMLElement | null;
  document.addEventListener('keydown', onKeydown, true);
  void nextTick(() => closeButton.value?.focus({ preventScroll: true }));
});

onBeforeUnmount(() => {
  document.removeEventListener('keydown', onKeydown, true);
  if (previousFocus?.isConnected) {
    previousFocus.focus({ preventScroll: true });
  }
});
</script>

<template>
  <div class="guide-backdrop" @pointerdown.self="emit('close')">
    <aside
      class="guide-drawer glass-raised"
      role="dialog"
      aria-modal="true"
      aria-labelledby="api-key-guide-title"
      data-testid="api-key-guide-drawer"
    >
      <header class="guide-header">
        <div>
          <h2 id="api-key-guide-title">获取 API Key</h2>
          <span class="guide-provider-pill">{{ guide.label }}</span>
        </div>
        <button ref="closeButton" type="button" class="guide-close" aria-label="关闭指南" data-testid="close-key-guide" @click="emit('close')">
          <X :size="16" />
        </button>
      </header>

      <ol class="guide-steps">
        <li v-for="(step, index) in guide.steps" :key="step.title">
          <span class="guide-step-index">{{ index + 1 }}</span>
          <div>
            <h3>{{ step.title }}</h3>
            <p>{{ step.detail }}</p>
          </div>
        </li>
      </ol>

      <footer class="guide-footer">
        <button
          v-if="guide.docsUrl && guide.docsTitle"
          type="button"
          class="guide-docs-card"
          @click="openExternal(guide.docsUrl)"
        >
          <div>
            <span>官方指南</span>
            <strong>{{ guide.docsTitle }}</strong>
          </div>
          <ExternalLink :size="16" aria-hidden="true" />
        </button>
        <p v-if="openError" class="inline-error" role="alert">{{ openError }}</p>
        <button
          v-if="guide.consoleUrl && guide.consoleLabel"
          type="button"
          class="button primary guide-console-btn"
          @click="openExternal(guide.consoleUrl)"
        >
          <ExternalLink :size="15" aria-hidden="true" />
          {{ guide.consoleLabel }}
        </button>
      </footer>
    </aside>
  </div>
</template>

<style scoped>
.guide-backdrop {
  position: fixed;
  inset: 0;
  z-index: 40;
  display: flex;
  justify-content: flex-end;
  padding: 16px;
  background: rgba(24, 48, 68, 0.27);
}
.guide-drawer {
  width: min(460px, 100%);
  height: 100%;
  display: flex;
  flex-direction: column;
  padding: 24px 28px;
  border-radius: 24px;
  background: var(--bg);
  border: 1px solid var(--line);
  overflow-y: auto;
}
.guide-header {
  display: flex;
  align-items: flex-start;
  justify-content: space-between;
  gap: 16px;
  padding-bottom: 20px;
  border-bottom: 1px solid var(--line);
}
.guide-header h2 { font-size: 24px; font-weight: 650; margin: 0 0 12px; }
.guide-provider-pill {
  display: inline-block;
  padding: 4px 12px;
  border-radius: 999px;
  background: var(--soft);
  border: 1px solid var(--accent-line);
  color: var(--accent-text);
  font-size: 12px;
  font-weight: 550;
}
.guide-close {
  width: 32px;
  height: 32px;
  display: grid;
  place-items: center;
  border: 1px solid var(--line);
  border-radius: 50%;
  background: var(--side);
  color: var(--muted);
}
.guide-steps {
  list-style: none;
  margin: 24px 0;
  padding: 0;
  display: grid;
  gap: 24px;
}
.guide-steps li { display: flex; align-items: flex-start; gap: 16px; }
.guide-step-index {
  width: 32px;
  height: 32px;
  flex-shrink: 0;
  display: grid;
  place-items: center;
  border-radius: 50%;
  background: var(--soft);
  border: 1px solid var(--accent-line);
  color: var(--accent-text);
  font-size: 13px;
  font-weight: 600;
}
.guide-steps h3 { font-size: 15px; font-weight: 600; margin: 0 0 6px; }
.guide-steps p { font-size: 13px; line-height: 1.65; color: var(--muted); }
.guide-footer {
  margin-top: auto;
  padding-top: 20px;
  border-top: 1px solid var(--line);
  display: grid;
  gap: 14px;
}
.guide-docs-card {
  width: 100%;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 12px;
  padding: 14px 16px;
  border: 1px solid var(--line);
  border-radius: 12px;
  background: var(--side);
  text-align: left;
}
.guide-docs-card:hover { border-color: var(--accent-line); background: var(--soft); }
.guide-docs-card span { display: block; font-size: 12px; font-weight: 600; color: var(--accent-text); margin-bottom: 4px; }
.guide-docs-card strong { font-size: 13.5px; font-weight: 500; color: var(--fg); }
.guide-docs-card svg { color: var(--accent-text); flex-shrink: 0; }
.guide-console-btn { width: 100%; min-height: 42px; }
</style>
