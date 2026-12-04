<script setup lang="ts">
import { computed, ref, useId } from 'vue';
import { CircleAlert } from 'lucide-vue-next';

defineProps<{ label: string; alignEnd?: boolean }>();

const id = useId();
const hovered = ref(false);
const focused = ref(false);
const dismissed = ref(false);
const visible = computed(() => (hovered.value || focused.value) && !dismissed.value);

function activate(event: MouseEvent) {
  (event.currentTarget as HTMLButtonElement).focus({ preventScroll: true });
  focused.value = true;
  dismissed.value = false;
}
</script>

<template>
  <span class="inline-help" :class="{ 'align-end': alignEnd }"
    @pointerenter="hovered = true; dismissed = false" @pointerleave="hovered = false">
    <button type="button" class="icon-button inline-help-button" :aria-label="label" :aria-describedby="id"
      @focus="focused = true; dismissed = false" @blur="focused = false" @click="activate"
      @keydown.esc.stop="dismissed = true">
      <CircleAlert :size="16" aria-hidden="true" />
    </button>
    <span v-show="visible" :id="id" class="inline-help-tooltip" role="tooltip"><slot /></span>
  </span>
</template>

<style scoped>
.inline-help { position: relative; display: inline-flex; flex: none; }
.inline-help-button { width: 28px; height: 28px; }
.inline-help-tooltip {
  position: absolute; z-index: 10; inset-block-start: 100%; inset-inline-start: 0;
  width: max-content; max-width: min(240px, 52vw);
  padding: 8px 10px; border: 1px solid var(--line); border-radius: var(--radius-control);
  background: var(--bg); color: var(--fg); box-shadow: var(--glass-shadow);
  font-size: var(--font-size-label); line-height: 1.6; white-space: normal;
}
.align-end .inline-help-tooltip { inset-inline: auto 0; }
</style>
