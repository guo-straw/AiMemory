import codex from './assets/providers/codex.png';
import harness from './assets/providers/harness.png';
import gemini from './assets/providers/gemini.png';
import minimax from './assets/providers/minimax-code.png';
import antigravity from './assets/providers/antigravity.svg';
import type { ClientSource } from './types';

export const clientMarks = {
  codex, harness, gemini, minimax, antigravity,
  'codex-cli': codex,
  'codex-app': codex,
  'antigravity-cli': antigravity,
  'antigravity-app': antigravity,
} satisfies Record<ClientSource | 'antigravity', string>;
