export interface Repository {
  id: string;
  name: string;
  remote: string;
  memoryCount: number;
}

export interface Workspace {
  root: string;
  repositories: Repository[];
  warnings: string[];
}

export interface RepositoryInput {
  name: string;
  remote: string;
}

export type MemoryPriority = 'core' | 'important' | 'normal' | 'reference';
export type MemoryScope = 'current' | 'historical' | 'forgotten';
export type MemoryStateChange =
  | { action: 'set_priority'; priority: MemoryPriority }
  | { action: 'forget' }
  | { action: 'restore'; priority?: MemoryPriority };

export const PRIORITY_LABELS: Record<MemoryPriority, string> = {
  core: '核心', important: '重要', normal: '常规', reference: '参考',
};

export interface MemorySummary {
  id: string;
  repositoryId: string;
  title: string;
  summary: string;
  kind: string;
  tags: string[];
  updatedAt: string;
  path: string;
  embeddingStatus: 'unconfigured' | 'pending' | 'processing' | 'ready' | 'failed';
  embeddingError: string | null;
  priority: MemoryPriority;
  priorityOwner: 'manual' | 'auto';
  priorityReason: string | null;
  retentionState: 'active' | 'forgotten';
  retentionOwner: 'manual' | 'auto';
  retentionReason: string | null;
  retentionChangedAt: string | null;
  conclusionState: 'current' | 'superseded' | 'withdrawn';
  conclusionAsOf: string | null;
  supersededBy: string | null;
  attachmentCount: number;
}

export interface MemoryRecord extends MemorySummary {
  markdown: string;
  relatedIds: string[];
  outgoingRelatedIds: string[];
  codePaths: string[];
  source: string | null;
  revision: string;
  currentConclusion: string;
  conclusionOwner: 'auto' | 'manual';
  suggestions: { sourceId: string; summary: string }[];
  evidenceSources: EvidenceSource[];
  attachments: Attachment[];
}

export interface Attachment {
  fileId: string;
  versionId: string | null;
  name: string;
  originalPath: string;
  backupPath: string | null;
  capturedAt: string | null;
  linkedAt: string;
  sourceId: string | null;
  available: boolean;
  error: string | null;
}

export interface FileVersion {
  id: string;
  size: number;
  capturedAt: string;
}

export interface FileManifest {
  id: string;
  name: string;
  repositoryId: string;
  originalPath: string;
  latestVersionId: string | null;
  lastCapturedAt: string | null;
  versions: FileVersion[];
}

export interface FileView extends FileManifest {
  memories: { id: string; title: string; forgotten: boolean; versionId: string | null; sourceId: string | null; unreadable: string | null }[];
}

export type FileChange =
  | { action: 'add'; path: string }
  | { action: 'link'; fileId: string; versionId: string }
  | { action: 'unlink'; fileId: string }
  | { action: 'retry'; fileId: string; sourceId: string | null };

export interface EvidenceSource {
  sourceId: string;
  sessionId: string;
  turnId: string;
  messageRole: string | null;
  status: 'located' | 'unresolved' | 'section_only';
  startLine: number | null;
  endLine: number | null;
  quote?: string;
}

export interface MemoryGraphEdge {
  source: string;
  target: string;
  attachment?: { versionId: string | null };
}

export interface MemoryGraph {
  nodes: MemorySummary[];
  edges: MemoryGraphEdge[];
  files?: FileManifest[];
}

export interface MemoryInput {
  id?: string;
  repositoryId: string;
  title: string;
  kind: string;
  tags: string[];
  markdown: string;
  relatedIds: string[];
  revision?: string;
  source?: string | null;
}

export type ServiceProvider = 'openai' | 'deepseek' | 'custom';

export interface ServiceConfig {
  provider?: ServiceProvider | null;
  baseUrl: string;
  model: string;
  hasApiKey: boolean;
}

export interface ServiceInput {
  provider?: ServiceProvider;
  baseUrl: string;
  model: string;
  apiKey?: string;
}

export type ClientSource = 'codex' | 'harness';

export interface AppSettings {
  chat: ServiceConfig;
  embedding: ServiceConfig;
  codexDirectory: string;
  harnessDirectory: string;
  archiveSources: ClientSource[];
  archiveEnabled: boolean;
  archiveStartedAt: string | null;
  runInBackground: boolean;
}

export interface SettingsInput {
  chat: ServiceInput;
  embedding: ServiceInput;
  codexDirectory: string;
  harnessDirectory: string;
  archiveSources: ClientSource[];
  archiveEnabled: boolean;
  runInBackground: boolean;
}

export interface ConnectionTest {
  message: string;
  latencyMs: number;
  inputTokens: number;
  outputTokens: number;
  usageReported: boolean;
}

export interface ArchiveTurn {
  client: ClientSource;
  sourceId: string;
  repository: string;
  sessionId: string;
  turnId: string;
  completedAt: string;
  status: 'pending' | 'extracting' | 'saved' | 'failed' | 'skipped';
  memoryCount: number;
  chatInputTokens: number;
  chatOutputTokens: number;
  embeddingInputTokens: number;
  chatLatencyMs: number | null;
  embeddingLatencyMs: number | null;
  error: string | null;
  usageIncomplete: boolean;
}

export interface ArchiveStatus {
  enabled: boolean;
  startedAt: string | null;
  scanning: boolean;
  processedTurns: number;
  writtenMemories: number;
  memoryWrites: number;
  pendingEmbeddings: number;
  failedEmbeddings: number;
  failedEmbeddingDetails: { memoryId: string; error: string | null }[];
  processingEmbeddings: number;
  chatInputTokens: number;
  chatOutputTokens: number;
  embeddingInputTokens: number;
  recentTurns: ArchiveTurn[];
  lastError: string | null;
  usageIncomplete: boolean;
}

export interface SearchRequest {
  query?: string;
  repositoryId: string | null;
  limit?: number;
  mode?: 'auto' | 'keyword' | 'id';
  groupOf?: string;
  offset?: number;
  includeHistorical?: boolean;
}

export interface SearchHit extends MemorySummary {
  score: number;
  groupCount: number;
  matchedSections: { title: string; status: 'current' | 'historical' | 'suggested' }[];
  matchesHistoryOnly: boolean;
  matchTier: 'strong' | 'candidate';
  matchBasis: string[];
}

export interface SearchResponse {
  resultStatus: 'matched' | 'candidates_only' | 'no_match';
  results: SearchHit[];
  queryVectorCached: boolean;
  queryUsageReported: boolean;
  embeddingInputTokens: number;
  embeddingLatencyMs: number;
  localSearchMs: number;
  pendingEmbeddings: number;
  searchMode: 'keyword' | 'semantic' | 'hybrid' | 'id' | 'group';
  scoreKind: 'text' | 'cosine' | 'rrf' | 'id';
  fallbackReason?: string;
  groupOf?: string;
  offset?: number;
  total?: number;
  hasMore?: boolean;
}

export interface McpInfo {
  dataDirectory: string;
  vaultRoot: string;
}

export interface McpHttpStatus {
  running: boolean;
  url: string;
  error?: string | null;
}

export type MemoryAccessTool = 'search_memories' | 'list_memory_sections' | 'read_memory';

interface MemoryAccessContent {
  repository?: string;
  title?: string;
  markdown?: string;
  results?: { id: string; title: string; summary: string }[];
  sections?: { id: string; title: string }[];
}

export interface MemoryAccess {
  id: string;
  sessionId: string;
  timestamp: string;
  server: string;
  tool: MemoryAccessTool;
  status: string;
  arguments: Record<string, unknown> | null;
  result: { structuredContent?: MemoryAccessContent; content?: unknown[]; isError?: boolean } | null;
  error: unknown;
}

export interface AppUpdateResult {
  latestVersion: string;
  status: 'available' | 'current' | 'ahead';
  releaseUrl: string;
  installer: UpdateInstaller | null;
}

export interface UpdateInstaller {
  assetId: number;
  name: string;
  size: number;
}

export interface ReconcileSelection {
  previousId: string;
  currentId: string;
  previousRevision: string;
  currentRevision: string;
}

export interface ReconcileCandidate extends ReconcileSelection {
  previousTitle: string;
  currentTitle: string;
  previousConclusion: string;
  currentConclusion: string;
  previousEvidence: EvidenceSource[];
  currentEvidence: EvidenceSource[];
  previousAsOf: string | null;
  currentAsOf: string | null;
  canForget: boolean;
}
