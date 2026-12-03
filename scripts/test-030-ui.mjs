import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { registerHooks, stripTypeScriptTypes } from 'node:module';
import { extname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { compileScript, parse } from 'vue/compiler-sfc';
import { createRenderer, h, markRaw, nextTick, reactive } from 'vue';

registerHooks({
  resolve(specifier, context, nextResolve) {
    if (specifier.startsWith('.') && context.parentURL && !extname(specifier)) {
      const candidate = new URL(specifier + '.ts', context.parentURL);
      if (existsSync(candidate)) return nextResolve(candidate.href, context);
    }
    return nextResolve(specifier, context);
  },
  load(url, context, nextLoad) {
    if (url.endsWith('.vue')) {
      const filename = fileURLToPath(url);
      const { descriptor } = parse(readFileSync(filename, 'utf8'), { filename });
      const { content } = compileScript(descriptor, {
        id: filename,
        inlineTemplate: true,
        templateOptions: { compilerOptions: { hoistStatic: false } },
      });
      return { format: 'module', source: stripTypeScriptTypes(content), shortCircuit: true };
    }
    if (url.endsWith('.ts')) {
      return { format: 'module', source: stripTypeScriptTypes(readFileSync(new URL(url), 'utf8')), shortCircuit: true };
    }
    if (/[.](svg|png)$/.test(url)) {
      return { format: 'module', source: 'export default ' + JSON.stringify(url), shortCircuit: true };
    }
    if (url === new URL('../package.json', import.meta.url).href) {
      const data = JSON.parse(readFileSync(new URL(url), 'utf8'));
      return { format: 'module', source: 'export const version = ' + JSON.stringify(data.version), shortCircuit: true };
    }
    return nextLoad(url, context);
  },
});

function element(tag, text = '') {
  return markRaw({
    tag,
    text,
    children: [],
    parent: null,
    props: {},
    style: {},
    checked: false,
    listeners: new Map(),
    get isConnected() {
      let cur = this;
      while (cur) {
        if (cur === body) return true;
        cur = cur.parent;
      }
      return false;
    },
    getRootNode() { return globalThis.document; },
    addEventListener(name, handler) { this.listeners.set(name, [...(this.listeners.get(name) ?? []), handler]); },
    removeEventListener(name, handler) { this.listeners.set(name, (this.listeners.get(name) ?? []).filter(item => item !== handler)); },
    dispatch(name) { for (const handler of this.listeners.get(name) ?? []) handler({ target: this }); },
    focus() {
      if (this.isConnected && this.props.disabled !== true && this.props.disabled !== '') globalThis.document.activeElement = this;
    },
    select() {},
    closest() { return null; },
    getBoundingClientRect() { return { left: 0, top: 0, right: 200, bottom: 40, width: 200, height: 40 }; },
    clientHeight: 100, scrollTop: 0,
  });
}
const body = element('body');
function containsNode(root, target) {
  for (let cur = target; cur; cur = cur.parent) {
    if (cur === root) return true;
  }
  return false;
}
const renderer = createRenderer({
  createElement: tag => element(tag),
  createText: text => element('#text', text),
  createComment: text => element('#comment', text),
  querySelector: selector => selector === 'body' ? body : null,
  setText: (node, text) => { node.text = text; },
  setElementText: (node, text) => { node.text = text; node.children = []; },
  patchProp(node, key, _previous, value) {
    node.props[key] = value;
    if (key === 'value') { node.value = value; node._value = value; }
    if (key === 'checked') node.checked = value;
    if (key === 'style' && value && typeof value === 'object') Object.assign(node.style, value);
  },
  insert(node, parent, anchor = null) {
    if (node.parent) node.parent.children.splice(node.parent.children.indexOf(node), 1);
    const index = anchor ? parent.children.indexOf(anchor) : -1;
    parent.children.splice(index < 0 ? parent.children.length : index, 0, node);
    node.parent = parent;
  },
  remove(node) {
    if (globalThis.document.activeElement && containsNode(node, globalThis.document.activeElement)) {
      globalThis.document.activeElement = body;
    }
    if (node.parent) node.parent.children.splice(node.parent.children.indexOf(node), 1);
    node.parent = null;
  },
  parentNode: node => node.parent,
  nextSibling: node => node.parent?.children[node.parent.children.indexOf(node) + 1] ?? null,
});

const docListeners = new Map();
globalThis.Document = class Document {};
globalThis.ShadowRoot = class ShadowRoot {};
globalThis.document = Object.assign(new globalThis.Document(), {
  body,
  hidden: false,
  activeElement: body,
  addEventListener(name, handler) { docListeners.set(name, [...(docListeners.get(name) ?? []), handler]); },
  removeEventListener(name, handler) { docListeners.set(name, (docListeners.get(name) ?? []).filter(item => item !== handler)); },
  querySelector: () => null,
});
globalThis.getComputedStyle = () => ({ colorScheme: 'light', getPropertyValue: () => '' });
globalThis.isTauri = true;
globalThis.window = {
  innerWidth: 1440,
  innerHeight: 960,
  addEventListener() {},
  removeEventListener() {},
  matchMedia: () => ({ matches: false, addEventListener() {}, removeEventListener() {} }),
  __TAURI_INTERNALS__: {
    invoke: async (command, args) => {
      calls.push({ command, args });
      return handleInvoke(command, args);
    },
  },
};

const calls = [];
let nextChosenDir = '/Volumes/Test/Project/NewFolder';
let cliScanMissing = false;
let mcpRunning = true;
let memberQuote = '还是使用在线 api 吧';
let memberReadHook = null;
let ruleWriteShouldFail = false;
let manualRuleWritten = false;

const sampleTopics = [
  {
    id: 'TOP-1',
    repositoryId: 'repo-1',
    title: '检索与向量索引',
    content: '查询向量由在线 API 生成。',
    revision: 5,
    owner: 'manual',
    updatedAt: '2026-12-03T10:00:00Z',
    stale: true,
    members: [
      { memoryId: 'MEM-1', sourceRevision: 'r1', currentRevision: 'r2', title: '向量服务保留在线 API', changed: true },
    ],
  },
];

const sampleTasks = [
  {
    id: 'TASK-1',
    topicId: 'TOP-1',
    inputHash: 'h1',
    topicRevision: 5,
    members: [{ memoryId: 'MEM-1', sourceRevision: 'r1', currentRevision: 'r2', title: '向量服务保留在线 API', changed: true }],
    status: 'review',
    claimant: 'Codex',
    proposal: '查询向量由在线 API 生成；重复查询复用缓存。',
    createdAt: '2026-12-03T10:05:00Z',
  },
];

async function handleInvoke(command, args) {
  if (command === 'plugin:dialog|open') return nextChosenDir;
  if (command === 'api_models') return ['gpt-4o-mini', 'deepseek-v4.1-flash'];
  if (command === 'api_test') return { message: 'ok', latencyMs: 12, inputTokens: 10, outputTokens: 5, usageReported: true };
  if (command === 'codex_cli_scan') return cliScanMissing ? [] : [{ path: '/opt/homebrew/bin/codex', version: 'codex 0.5.0', loginStatus: 'Logged in using ChatGPT' }];
  if (command === 'codex_cli_inspect') return { path: args.path, version: 'codex 0.5.0', loginStatus: 'Logged in using ChatGPT' };
  if (command === 'codex_cli_models') return ['gpt-5.4', 'gpt-5.4-mini'];
  if (command === 'codex_cli_test') return '当前模型测试成功';
  if (command === 'mcp_http_status') return { running: mcpRunning, url: 'http://127.0.0.1:37241/mcp' };
  if (command === 'mcp_info') return { dataDirectory: '/data', vaultRoot: '/vault' };
  if (command === 'check_mcp_rules') {
    return {
      path: args.client === 'codex' ? '/Users/test-user/.codex/AGENTS.md' : '/Users/test-user/.dsh/AGENTS.md',
      rule: '<!-- KnowTrace managed rules begin -->\nrule\n<!-- KnowTrace managed rules end -->',
      written: (args.client === 'codex' && !ruleWriteShouldFail) || (args.client === 'harness' && manualRuleWritten),
      error: (args.client === 'codex' && !ruleWriteShouldFail) || (args.client === 'harness' && manualRuleWritten) ? null : '规则未写入或需要更新',
    };
  }
  if (command === 'write_mcp_rules') {
    if (ruleWriteShouldFail) {
      return { path: '/Users/test-user/.dsh/AGENTS.md', rule: '<!-- KnowTrace managed rules begin -->\nrule\n<!-- KnowTrace managed rules end -->', written: false, error: '文件没有写入权限' };
    }
    return { path: '/Users/test-user/.dsh/AGENTS.md', rule: '<!-- KnowTrace managed rules begin -->\nrule\n<!-- KnowTrace managed rules end -->', written: true, error: null };
  }
  if (command === 'topic_draft_list') return [{ id:'DRAFT-1',repositoryId:'repo-1',title:'待审草稿',content:'草稿内容',memoryIds:['MEM-1','MEM-2'],sourceRevisions:['r1','r2'],status:'review',topicId:null,createdAt:'2026-12-03T10:00:00Z' }];
  if (command === 'topic_draft_apply') return sampleTopics[0];
  if (command === 'topic_list') return sampleTopics;
  if (command === 'topic_read') return sampleTopics[0];
  if (command === 'topic_task_list') return sampleTasks;
  if (command === 'topic_task_prepare') return sampleTasks[0];
  if (command === 'topic_task_apply') return { ...sampleTopics[0], content: sampleTasks[0].proposal, revision: 6, stale: false };
  if (command === 'topic_context') return { text: '[MEM-1] 向量服务保留在线 API：使用在线 API', estimatedTokens: 18, maxChars: args.maxChars, truncated: false };
  if (command === 'memory_reconcile_preview') return [];
  if (command === 'memory_read' && memberReadHook) return memberReadHook();
  if (command === 'memory_read') return { summary: { id: 'MEM-1', title: '向量服务保留在线 API' }, id: 'MEM-1', evidenceSources: [{ sourceId: 's1', sessionId: 'ses', turnId: 't1', messageRole: 'user', status: 'located', startLine: 1, endLine: 2, quote: memberQuote }] };
  return null;
}

const apps = [];
function mount(component, initialProps) {
  const container = element('div');
  container.parent = body;
  body.children.push(container);
  const props = reactive(initialProps);
  const vnode = h({ render: () => h(component, { ...props }) });
  renderer.render(vnode, container);
  const unmount = () => {
    renderer.render(null, container);
    const idx = body.children.indexOf(container);
    if (idx >= 0) body.children.splice(idx, 1);
    container.parent = null;
  };
  apps.push({ unmount });
  return {
    root: container,
    props,
    vnode,
    close: unmount,
  };
}

const settle = async () => {
  await nextTick();
  await new Promise(resolve => setTimeout(resolve, 15));
  await nextTick();
};

function* nodes(node) {
  yield node;
  for (const child of node.children ?? []) yield* nodes(child);
}
const text = node => [...nodes(node)].map(item => item.text).join('');
const byId = (root, id) => [...nodes(root)].find(node => node.props['data-testid'] === id);
const clickNode = node => {
  assert.ok(node, 'target node must exist');
  assert.ok(!node.props.disabled, 'target node must not be disabled');
  node.focus();
  node.props.onClick?.({ currentTarget: node, target: node, preventDefault() {}, stopPropagation() {} });
};
const inputNode = (node, value) => {
  assert.ok(node, 'target input node must exist');
  assert.ok(!node.props.disabled, 'target input node must not be disabled');
  node.focus();
  node.value = value;
  node._value = value;
  node.props['onUpdate:modelValue']?.(value);
  node.props.onInput?.({ currentTarget: node, target: node });
  node.dispatch('input');
};
const toggleCheckbox = (node, checked) => {
  assert.ok(node, 'target checkbox node must exist');
  assert.ok(!node.props.disabled, 'target checkbox node must not be disabled');
  node.focus();
  node.checked = checked;
  node.props['onUpdate:modelValue']?.(checked);
  node.props.onChange?.({ currentTarget: node, target: node });
  node.dispatch('change');
};
const byAriaLabel = (root, label) => [...nodes(root)].find(node => node.props['aria-label'] === label);

const { default: SettingsPanel } = await import('../src/components/SettingsPanel.vue');
const { default: ModelService } = await import('../src/components/ModelService.vue');
const { default: McpConnection } = await import('../src/components/McpConnection.vue');
const { default: ArchivePanel } = await import('../src/components/ArchivePanel.vue');
const { default: TopicWorkbench } = await import('../src/components/TopicWorkbench.vue');
const { default: ProjectContextPanel } = await import('../src/components/ProjectContextPanel.vue');
const { default: ReconciliationPage } = await import('../src/components/ReconciliationPage.vue');

try {
  // 1. SettingsPanel: AiHubMix + Key guide + Codex CLI + Folder mode editing keeping ID
  const saves = [];
  const baseSettings = {
    chat: { provider: 'openai', baseUrl: 'https://api.openai.com/v1', model: 'gpt-6.2-astra', hasApiKey: true },
    embedding: { provider: 'openai', baseUrl: 'https://api.openai.com/v1', model: 'text-embedding-3-large', hasApiKey: true },
    codexDirectory: '/Users/test-user/.codex/sessions',
    harnessDirectory: '/Users/test-user/.dsh',
    archiveSources: ['codex'],
    archiveEnabled: true,
    archiveStartedAt: null,
    runInBackground: false,
    chatBackend: 'api',
    codexCliPath: '',
    codexCliModel: '',
    repositoryMode: 'git',
    repositoryRoots: [{ id: 'folder-abc', path: '/Volumes/Test/Project/AiMemory' }],
  };
  const sp = mount(SettingsPanel, {
    settings: baseSettings,
    workspace: { root: '/vault', repositories: [{ id: 'folder-abc', name: 'AiMemory', remote: '', memoryCount: 3 }], warnings: [] },
    saving: false,
    loading: false,
    onSave: input => saves.push(input),
  });
  await settle();

  clickNode(byId(sp.root, 'chat-provider-aihubmix')); await settle();
  clickNode(byId(sp.root, 'chat-fetch-models')); await settle();
  assert.equal(calls.at(-1).command, 'api_models');
  assert.equal(calls.at(-1).args.baseUrl, 'https://aihubmix.com/v1');

  // Defect 6 regression: manual model mode + apiKey/clearKey vs provider/endpoint switch
  clickNode(byId(sp.root, 'chat-provider-openai')); await settle();
  clickNode(byId(sp.root, 'chat-toggle-manual-model')); await settle();
  assert.ok(byId(sp.root, 'chat-manual-model'));
  inputNode(byId(sp.root, 'chat-manual-model'), 'custom-manual-model-id'); await settle();
  inputNode(byId(sp.root, 'chat-api-key'), 'sk-unsaved-123'); await settle();
  clickNode(byId(sp.root, 'chat-fetch-models')); await settle();
  assert.match(text(byId(sp.root, 'chat-service')), /列表已更新（2 个）/);
  clickNode(byId(sp.root, 'test-chat')); await settle();
  assert.ok(byId(sp.root, 'chat-test-result'));

  inputNode(byId(sp.root, 'chat-api-key'), 'sk-unsaved-456'); await settle();
  assert.ok(byId(sp.root, 'chat-manual-model'), 'modifying apiKey must keep manual model input visible');
  assert.equal(byId(sp.root, 'chat-manual-model').value, 'custom-manual-model-id');
  assert.equal(byId(sp.root, 'chat-api-key').value, 'sk-unsaved-456');
  assert.equal(byId(sp.root, 'chat-test-result'), undefined, 'modifying apiKey must invalidate test cache');
  assert.doesNotMatch(text(byId(sp.root, 'chat-service')), /列表已更新/, 'modifying apiKey must invalidate catalog cache');

  clickNode(byId(sp.root, 'chat-fetch-models')); await settle();
  assert.match(text(byId(sp.root, 'chat-service')), /列表已更新（2 个）/);
  clickNode(byId(sp.root, 'test-chat')); await settle();
  assert.ok(byId(sp.root, 'chat-test-result'));

  toggleCheckbox(byId(sp.root, 'chat-clear-key'), true); await settle();
  assert.ok(byId(sp.root, 'chat-manual-model'), 'checking clearKey must keep manual model input visible');
  assert.equal(byId(sp.root, 'chat-manual-model').value, 'custom-manual-model-id');
  assert.equal(byId(sp.root, 'chat-test-result'), undefined, 'checking clearKey must invalidate test cache');
  assert.doesNotMatch(text(byId(sp.root, 'chat-service')), /列表已更新/, 'checking clearKey must invalidate catalog cache');
  toggleCheckbox(byId(sp.root, 'chat-clear-key'), false); await settle();
  assert.ok(byId(sp.root, 'chat-manual-model'), 'unchecking clearKey must keep manual model input visible');
  assert.equal(byId(sp.root, 'chat-api-key').value, 'sk-unsaved-456');

  clickNode(byId(sp.root, 'chat-provider-custom')); await settle();
  assert.equal(byId(sp.root, 'chat-manual-model'), undefined, 'switching provider should reset manual mode');
  inputNode(byId(sp.root, 'chat-base-url'), 'http://localhost:11434/v1'); await settle();
  clickNode(byId(sp.root, 'chat-toggle-manual-model')); await settle();
  inputNode(byId(sp.root, 'chat-manual-model'), 'local-qwen-32b'); await settle();
  inputNode(byId(sp.root, 'chat-api-key'), 'sk-local-1'); await settle();
  inputNode(byId(sp.root, 'chat-api-key'), 'sk-local-2'); await settle();
  assert.ok(byId(sp.root, 'chat-manual-model'));
  assert.equal(byId(sp.root, 'chat-manual-model').value, 'local-qwen-32b');
  assert.equal(byId(sp.root, 'chat-base-url').value, 'http://localhost:11434/v1');
  inputNode(byId(sp.root, 'chat-base-url'), 'http://localhost:8000/v1'); await settle();
  assert.equal(byId(sp.root, 'chat-manual-model'), undefined, 'switching endpoint should reset manual mode');
  assert.equal(byId(sp.root, 'chat-api-key').value, 'sk-local-2');

  clickNode(byId(sp.root, 'chat-provider-openai')); await settle();
  assert.equal(byId(sp.root, 'chat-api-key').value, 'sk-unsaved-456');
  clickNode(byId(sp.root, 'chat-provider-aihubmix')); await settle();

  clickNode(byId(sp.root, 'chat-key-guide')); await settle();
  assert.ok(byId(sp.root, 'api-key-guide-drawer'));
  assert.match(text(byId(sp.root, 'api-key-guide-drawer')), /AiHubMix/);
  clickNode(byId(sp.root, 'close-key-guide')); await settle();
  assert.equal(byId(sp.root, 'api-key-guide-drawer'), undefined);

  clickNode(byId(sp.root, 'chat-backend-codexCli')); await settle();
  assert.ok(calls.some(c => c.command === 'codex_cli_scan'));
  assert.match(text(byId(sp.root, 'codex-cli-status')), /已登录/);
  clickNode(byId(sp.root, 'codex-cli-test')); await settle();
  assert.equal(text(byId(sp.root, 'codex-cli-test-result')), '当前模型测试成功');
  assert.match(text(byId(sp.root, 'codex-cli-test-usage')), /归档统计/);

  clickNode(byId(sp.root, 'settings-tab-library')); await settle();
  clickNode(byId(sp.root, 'repository-mode-folder')); await settle();
  nextChosenDir = '/Volumes/Test/Project/AiMemoryRenamed';
  clickNode(byId(sp.root, 'edit-folder-root-0')); await settle();
  clickNode(byId(sp.root, 'save-settings')); await settle();
  assert.equal(saves.at(-1).chatBackend, 'codexCli');
  assert.equal(saves.at(-1).repositoryMode, 'folder');
  assert.deepEqual(saves.at(-1).repositoryRoots, [{ id: 'folder-abc', path: '/Volumes/Test/Project/AiMemoryRenamed' }]);
  sp.close();

  // An unavailable CLI must not imply that an API request happened.
  cliScanMissing = true;
  const savedBackup = { provider: 'openai', baseUrl: 'https://api.openai.com/v1', model: 'gpt-6.1-terra', hasApiKey: false };
  const missing = mount(ModelService, {
    kind: 'chat', saved: savedBackup, disabled: false, chatBackend: 'codexCli', codexCliPath: '', codexCliModel: '',
    modelValue: { provider: 'openai', baseUrl: savedBackup.baseUrl, model: savedBackup.model, apiKey: '', clearKey: false },
  });
  await settle();
  assert.match(text(byId(missing.root, 'codex-cli-fallback-note')), /未配置备用 API，暂无法自动兜底/);
  assert.doesNotMatch(text(missing.root), /当前使用备用 API/);
  missing.props.modelValue.apiKey = 'synthetic-key'; await settle();
  assert.match(text(byId(missing.root, 'codex-cli-fallback-note')), /CLI 不可用时可使用备用 API/);
  missing.props.modelValue.clearKey = true; await settle();
  assert.match(text(byId(missing.root, 'codex-cli-fallback-note')), /未配置备用 API/);
  missing.close();
  cliScanMissing = false;

  // 2. McpConnection: rule write failure drawer -> copy / failed check / manual verify written=true close & focus restore -> retry success
  ruleWriteShouldFail = true;
  const mcp = mount(McpConnection, { workspaceRoot: '/vault', repositoryRoots: [{ id: 'folder-abc', path: '/project' }] });
  await settle();
  assert.match(text(mcp.root), /MCP 服务运行中 · 尚无写回记录/);
  assert.doesNotMatch(text(mcp.root), /MCP 已连通/);
  const initialRuleText = '<!-- KnowTrace managed rules begin -->\nrule\n<!-- KnowTrace managed rules end -->';
  clickNode(byId(mcp.root, 'mcp-write-rule-harness')); await settle();
  assert.ok(byId(mcp.root, 'mcp-rule-failure-drawer'));
  const closeBtn = byAriaLabel(mcp.root, '关闭抽屉');
  assert.ok(closeBtn, 'close button must exist');
  assert.ok(closeBtn.isConnected, 'close button must be connected');
  assert.equal(
    globalThis.document.activeElement?.props?.['aria-label'] ?? globalThis.document.activeElement?.props?.['data-testid'] ?? globalThis.document.activeElement?.tag,
    '关闭抽屉',
    'opening drawer should focus close button',
  );
  assert.match(text(byId(mcp.root, 'mcp-rule-error-reason')), /文件没有写入权限/);
  assert.equal(text(byId(mcp.root, 'mcp-rule-failure-path')), '/Users/test-user/.dsh/AGENTS.md');
  assert.equal(text(byId(mcp.root, 'mcp-rule-block')), initialRuleText);

  clickNode(byId(mcp.root, 'mcp-copy-rule-block')); await settle();
  assert.ok(byId(mcp.root, 'mcp-rule-failure-drawer'), 'copy must not close failure drawer');
  assert.equal(text(byId(mcp.root, 'mcp-rule-state-harness')), '写入失败', 'copy must not mark rule written');

  clickNode(byId(mcp.root, 'mcp-check-write-rule')); await settle();
  assert.ok(byId(mcp.root, 'mcp-rule-failure-drawer'), 'failed check must keep drawer open');
  assert.equal(text(byId(mcp.root, 'mcp-rule-state-harness')), '写入失败');
  assert.equal(text(byId(mcp.root, 'mcp-rule-failure-path')), '/Users/test-user/.dsh/AGENTS.md');
  assert.match(text(byId(mcp.root, 'mcp-rule-error-reason')), /规则未写入或需要更新/);
  assert.equal(text(byId(mcp.root, 'mcp-rule-block')), initialRuleText);

  clickNode(byAriaLabel(mcp.root, '关闭抽屉')); await settle();
  assert.equal(byId(mcp.root, 'mcp-rule-failure-drawer'), undefined);
  assert.ok(globalThis.document.activeElement === byId(mcp.root, 'mcp-manual-rule-harness'), 'closing drawer should restore trigger button focus');

  clickNode(byId(mcp.root, 'mcp-manual-rule-harness')); await settle();
  assert.ok(byId(mcp.root, 'mcp-rule-failure-drawer'));
  assert.ok(globalThis.document.activeElement === byAriaLabel(mcp.root, '关闭抽屉'));
  ruleWriteShouldFail = false;
  manualRuleWritten = true;
  clickNode(byId(mcp.root, 'mcp-check-write-rule')); await settle();
  assert.equal(byId(mcp.root, 'mcp-rule-failure-drawer'), undefined, 'manual verify written=true must close drawer');
  assert.equal(text(byId(mcp.root, 'mcp-rule-state-harness')), '手动写入已验证');
  assert.ok(globalThis.document.activeElement === byId(mcp.root, 'mcp-write-rule-harness'), 'manual verify close must restore trigger focus');

  ruleWriteShouldFail = true;
  clickNode(byId(mcp.root, 'mcp-write-rule-harness')); await settle();
  assert.ok(byId(mcp.root, 'mcp-rule-failure-drawer'));
  assert.doesNotMatch(text(mcp.root), /规则已手动写入并验证/, 'a new failed write clears previous verification feedback');
  ruleWriteShouldFail = false;
  clickNode(byId(mcp.root, 'mcp-retry-write-rule')); await settle();
  assert.equal(byId(mcp.root, 'mcp-rule-failure-drawer'), undefined);
  assert.equal(text(byId(mcp.root, 'mcp-rule-state-harness')), '已写入');
  assert.ok(globalThis.document.activeElement === byId(mcp.root, 'mcp-write-rule-harness'));
  assert.match(text(mcp.root), /DeepSeek Harness 规则已写入/);
  clickNode(byId(mcp.root, 'mcp-rule-scope')); await settle();
  const options = byId(body, 'mcp-rule-scope-options');
  const projectOption = [...nodes(options)].find(node => node.props.title === '写入范围：当前项目');
  clickNode(projectOption); await settle();
  assert.doesNotMatch(text(mcp.root), /DeepSeek Harness 规则已写入/, 'changing rule scope must clear old success feedback');
  ruleWriteShouldFail = true;
  clickNode(byId(mcp.root, 'mcp-write-rule-harness')); await settle();
  assert.equal(text(byId(mcp.root, 'mcp-rule-state-harness')), '写入失败');
  assert.doesNotMatch(text(mcp.root), /DeepSeek Harness 规则已写入/, 'failed write must not display previous success');
  mcp.close();
  mcpRunning = false;
  const stoppedMcp = mount(McpConnection, { workspaceRoot: '/vault' });
  await settle();
  assert.match(text(stoppedMcp.root), /MCP 服务未启动 · 尚无写回记录/);
  stoppedMcp.close();
  mcpRunning = true;

  // 3. ArchivePanel: assistant/cli/api breakdown & cli usage
  const ap = mount(ArchivePanel, {
    status: {
      enabled: true,
      startedAt: '2026-12-03T08:00:00Z',
      scanning: false,
      processedTurns: 12,
      writtenMemories: 8,
      memoryWrites: 8,
      assistantTurns: 7,
      cliTurns: 3,
      apiTurns: 2,
      cliRequests: 4,
      cliInputTokens: 600,
      cliOutputTokens: 120,
      cliUsageIncomplete: false,
      pendingEmbeddings: 0,
      failedEmbeddings: 0,
      failedEmbeddingDetails: [],
      processingEmbeddings: 0,
      chatInputTokens: 900,
      chatOutputTokens: 200,
      embeddingInputTokens: 450,
      recentTurns: [
        { client: 'codex', sourceId: 's1', repository: 'AiMemory', sessionId: 'ses1', turnId: 't1', completedAt: '2026-12-03T10:00:00Z', status: 'saved', archiveSource: 'cli', fallbackReason: null, memoryCount: 1, chatInputTokens: 0, chatOutputTokens: 0, embeddingInputTokens: 50, chatLatencyMs: 0, embeddingLatencyMs: 20, error: null, usageIncomplete: false },
      ],
      lastError: null,
      usageIncomplete: false,
    },
    memories: [],
    readError: '',
    retrying: false,
  });
  await settle();
  assert.match(text(byId(ap.root, 'assistant-turns')), /7/);
  assert.match(text(byId(ap.root, 'api-turns')), /2/);
  assert.match(text(byId(ap.root, 'codex-cli-usage-card')), /720/);
  ap.close();

  // A selected topic can be refreshed while this component stays mounted.
  const workbench = mount(TopicWorkbench, { repositoryId: 'repo-1', repositories: [{ id: 'repo-1', name: 'AiMemory', remote: '', memoryCount: 1 }], memories: [], topics: structuredClone(sampleTopics), tasks: [] });
  await settle();
  assert.match(text(workbench.root), /查询向量由在线 API 生成/);
  clickNode(byId(workbench.root, 'view-topic-evidence')); await settle();
  assert.match(text(workbench.root), /还是使用在线 api 吧/);
  memberQuote = '新的来源原文';
  workbench.props.topics = [{ ...structuredClone(sampleTopics[0]), revision: 6, content: '主题的新结论', stale: false, members: [{ ...sampleTopics[0].members[0], currentRevision: 'r3', changed: false }] }];
  await settle();
  assert.match(text(workbench.root), /主题的新结论/, 'same-id refreshed topic must display its latest conclusion');
  assert.match(text(workbench.root), /新的来源原文/, 'changed member revision must refresh its evidence');
  assert.doesNotMatch(text(workbench.root), /还是使用在线 api 吧/);
  let finishOldRead;
  memberReadHook = () => new Promise(resolve => { finishOldRead = resolve; });
  workbench.props.topics = [{ ...workbench.props.topics[0], members: [{ ...workbench.props.topics[0].members[0], currentRevision: 'r4' }] }];
  await settle();
  assert.doesNotMatch(text(workbench.root), /新的来源原文/, 'stale evidence must be removed while the new revision loads');
  memberReadHook = null;
  memberQuote = '第五版原文';
  workbench.props.topics = [{ ...workbench.props.topics[0], members: [{ ...workbench.props.topics[0].members[0], currentRevision: 'r5' }] }];
  await settle();
  assert.match(text(workbench.root), /第五版原文/);
  finishOldRead({ evidenceSources: [{ sourceId: 'late', quote: '过期异步原文' }] });
  await settle();
  assert.doesNotMatch(text(workbench.root), /过期异步原文/, 'an older request must not restore stale evidence');
  workbench.props.topics = [{ ...workbench.props.topics[0], members: [{ ...workbench.props.topics[0].members[0], currentRevision: null, changed: true }] }];
  await settle();
  assert.doesNotMatch(text(workbench.root), /第五版原文/, 'unavailable member must not retain cached evidence');
  workbench.close();

  // 4. ProjectContextPanel & ReconciliationPage: real topic_context & topic_task_apply
  const ctx = mount(ProjectContextPanel, { repositoryId: 'repo-1', repositories: [{ id: 'repo-1', name: 'AiMemory', remote: '', memoryCount: 1 }], topics: sampleTopics });
  await settle();
  assert.equal(calls.at(-1).command, 'topic_context');
  assert.match(text(byId(ctx.root, 'context-preview-text')), /MEM-1/);
  ctx.close();

  const rec = mount(ReconciliationPage, { repositoryId: 'repo-1', onTopicApplied() {} });
  await settle();
  assert.match(text(byId(rec.root, 'topic-task-review')), /待审阅/);
  clickNode(byId(rec.root, 'apply-topic-task')); await settle();
  assert.equal(calls.some(c => c.command === 'topic_task_apply' && c.args.id === 'TASK-1'), true);
  clickNode(byId(rec.root, 'reconcile-tab-drafts')); await settle();
  clickNode(byId(rec.root, 'apply-topic-draft')); await settle();
  assert.ok(calls.some(c => c.command === 'topic_draft_apply' && c.args.id === 'DRAFT-1'));
  rec.close();

  console.log('0.3.0 前端 UI 检查通过：AiHubMix、Key 指南、Codex CLI、文件夹编辑保留 ID、MCP 规则写入/失败抽屉、分项用量、topic_context 与 topic_task_apply');
} finally {
  for (const app of apps) app.unmount();
}
