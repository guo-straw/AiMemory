<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, useAttrs, useId, watch } from 'vue';
import { Check, ChevronDown, Search } from 'lucide-vue-next';

export interface ModelOption {
  value: string;
  label: string;
  badge?: string;
}

defineOptions({ inheritAttrs: false });
const props = withDefaults(defineProps<{
  modelValue: string;
  options: ModelOption[];
  placeholder?: string;
  disabled?: boolean;
  searchable?: boolean;
}>(), {
  placeholder: '选择模型或手动输入',
  disabled: false,
  searchable: true,
});
const emit = defineEmits<{ 'update:modelValue': [value: string] }>();

const attrs = useAttrs();
const trigger = ref<HTMLButtonElement>();
const searchInput = ref<HTMLInputElement>();
const dropdown = ref<HTMLElement>();
const opened = ref(false);
const query = ref('');
const activeIndex = ref(0);
const uid = useId();
const listId = `${uid}-listbox`;

const selectedOption = computed(() => props.options.find(item => item.value === props.modelValue));
const displayLabel = computed(() => selectedOption.value?.label || props.modelValue || props.placeholder);
const filteredOptions = computed(() => {
  const needle = query.value.trim().toLowerCase();
  if (!needle) return props.options;
  return props.options.filter(item =>
    item.label.toLowerCase().includes(needle) || item.value.toLowerCase().includes(needle),
  );
});

watch(() => props.disabled, disabled => {
  if (disabled) closeMenu(false);
});
watch(filteredOptions, list => {
  activeIndex.value = list.length ? Math.min(activeIndex.value, list.length - 1) : 0;
});

async function openMenu() {
  if (props.disabled) return;
  query.value = '';
  const current = props.options.findIndex(item => item.value === props.modelValue);
  activeIndex.value = current >= 0 ? current : 0;
  opened.value = true;
  await nextTick();
  if (props.searchable) searchInput.value?.focus({ preventScroll: true });
}

function closeMenu(restoreFocus = false) {
  opened.value = false;
  query.value = '';
  if (restoreFocus) trigger.value?.focus({ preventScroll: true });
}

function selectOption(option: ModelOption) {
  emit('update:modelValue', option.value);
  closeMenu(true);
}

function onTriggerKeydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === 'Escape' && opened.value) {
    event.preventDefault();
    event.stopPropagation();
    closeMenu(true);
    return;
  }
  if (['ArrowDown', 'ArrowUp', 'Enter', ' '].includes(event.key)) {
    event.preventDefault();
    if (!opened.value) void openMenu();
    else if (event.key === 'Enter' && filteredOptions.value[activeIndex.value]) {
      selectOption(filteredOptions.value[activeIndex.value]);
    }
  }
}

function onDropdownKeydown(event: KeyboardEvent) {
  if (event.isComposing) return;
  if (event.key === 'Escape') {
    event.preventDefault();
    event.stopPropagation();
    closeMenu(true);
    return;
  }
  if (event.key === 'Tab') {
    closeMenu(false);
    return;
  }
  const list = filteredOptions.value;
  if (!list.length) return;
  if (event.key === 'ArrowDown') {
    event.preventDefault();
    activeIndex.value = (activeIndex.value + 1) % list.length;
  } else if (event.key === 'ArrowUp') {
    event.preventDefault();
    activeIndex.value = (activeIndex.value + list.length - 1) % list.length;
  } else if (event.key === 'Enter') {
    event.preventDefault();
    selectOption(list[activeIndex.value]);
  }
}

function onPointerOutside(event: PointerEvent) {
  if (!opened.value) return;
  const path = event.composedPath();
  if (!path.includes(trigger.value!) && !path.includes(dropdown.value!)) {
    closeMenu(false);
  }
}

onMounted(() => document.addEventListener('pointerdown', onPointerOutside));
onBeforeUnmount(() => document.removeEventListener('pointerdown', onPointerOutside));
</script>

<template>
  <div class="model-combobox">
    <button
      ref="trigger"
      v-bind="attrs"
      type="button"
      class="model-combobox-trigger"
      role="combobox"
      aria-haspopup="listbox"
      :aria-expanded="opened"
      :aria-controls="listId"
      :disabled="disabled"
      :class="{ placeholder: !modelValue && !selectedOption }"
      @click="opened ? closeMenu(false) : openMenu()"
      @keydown="onTriggerKeydown"
    >
      <span class="model-combobox-label">{{ displayLabel }}</span>
      <ChevronDown :size="15" aria-hidden="true" />
    </button>

    <div v-if="opened" ref="dropdown" class="model-combobox-dropdown" @keydown="onDropdownKeydown">
      <div v-if="searchable" class="model-combobox-search">
        <Search :size="14" aria-hidden="true" />
        <input
          ref="searchInput"
          v-model="query"
          type="text"
          placeholder="搜索名称或模型 ID"
          aria-label="搜索模型"
          spellcheck="false"
        />
      </div>
      <div :id="listId" class="model-combobox-list" role="listbox" :aria-label="attrs['aria-label'] as string | undefined">
        <button
          v-for="(option, index) in filteredOptions"
          :key="option.value || '__empty__'"
          type="button"
          role="option"
          class="model-combobox-option"
          :class="{ selected: option.value === modelValue, active: index === activeIndex }"
          :aria-selected="option.value === modelValue"
          @pointermove="activeIndex = index"
          @click="selectOption(option)"
        >
          <span class="option-check">
            <Check v-if="option.value === modelValue" :size="14" aria-hidden="true" />
          </span>
          <span class="option-text">{{ option.label }}</span>
          <span class="option-badge">{{ option.value === modelValue ? '已选择' : (option.badge ?? '') }}</span>
        </button>
        <p v-if="!filteredOptions.length" class="model-combobox-empty">未匹配到模型，可使用下方手动输入</p>
      </div>
    </div>
  </div>
</template>

<style scoped>
.model-combobox { position: relative; min-width: 0; }
.model-combobox-trigger {
  width: 100%;
  min-height: 38px;
  padding: 7px 12px;
  display: flex;
  align-items: center;
  justify-content: space-between;
  gap: 10px;
  border: 1px solid var(--line);
  border-radius: 10px;
  background: var(--bg);
  color: var(--fg);
  font-size: var(--font-size-body);
  font-weight: 400;
  text-align: left;
}
.model-combobox-trigger:hover:not(:disabled) { border-color: var(--accent-line); }
.model-combobox-trigger[aria-expanded="true"] { border-color: var(--accent); box-shadow: 0 0 0 2px color-mix(in srgb, var(--accent) 12%, transparent); }
.model-combobox-trigger.placeholder { color: var(--muted); }
.model-combobox-trigger > svg { flex-shrink: 0; color: var(--muted); }
.model-combobox-label { min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.model-combobox-dropdown {
  margin-top: 8px;
  padding: 8px;
  border: 1px solid var(--accent-line);
  border-radius: 12px;
  background: var(--bg);
  box-shadow: var(--glass-shadow);
}
.model-combobox-search {
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 7px 10px;
  border: 1px solid var(--line);
  border-radius: 8px;
  background: var(--side);
  margin-bottom: 6px;
}
.model-combobox-search > svg { color: var(--muted); flex-shrink: 0; }
.model-combobox-search input {
  width: 100%;
  border: 0;
  outline: 0;
  padding: 0;
  background: transparent;
  color: var(--fg);
  font-size: var(--font-size-label);
}
.model-combobox-search input::placeholder { color: var(--faint); }
.model-combobox-list { max-height: 210px; overflow-y: auto; display: grid; gap: 2px; }
.model-combobox-option {
  width: 100%;
  display: flex;
  align-items: center;
  gap: 8px;
  padding: 8px 10px;
  border: 1px solid transparent;
  border-radius: 8px;
  background: transparent;
  color: var(--fg);
  font-size: var(--font-size-body);
  text-align: left;
}
.model-combobox-option.active { background: var(--side); }
.model-combobox-option.selected { background: var(--soft); border-color: var(--accent-line); color: var(--accent-text); font-weight: 550; }
.option-check { width: 16px; display: inline-grid; place-items: center; flex-shrink: 0; color: var(--accent-text); }
.option-text { min-width: 0; flex: 1; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.option-badge { flex-shrink: 0; font-size: 11px; color: var(--muted); }
.model-combobox-option.selected .option-badge { color: var(--accent-text); font-weight: 550; }
.model-combobox-empty { padding: 12px 10px; color: var(--muted); font-size: var(--font-size-label); text-align: center; }
</style>
