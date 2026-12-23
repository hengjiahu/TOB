#!/usr/bin/env node
/**
 * 防爆 Context 派工腳本（相容 Windows PowerShell 與 Node 16+）
 *
 * 用法：
 *   node scripts/dispatch.mjs          # 預設 --fast
 *   node scripts/dispatch.mjs --fast   # 輕量／快速模型
 *   node scripts/dispatch.mjs --smart  # 高階推理模型
 *
 * 可選環境變數：
 *   WORKER_CLI          指定 CLI 工具（gemini | codex | claude | ollama），預設自動偵測
 *   WORKER_FAST_MODEL   覆寫 --fast 使用的模型名稱
 *   WORKER_SMART_MODEL  覆寫 --smart 使用的模型名稱
 */

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';

const ROOT = process.cwd();
const AGENT_DIR = path.join(ROOT, '.agent');
const TASK_PATH = path.join(AGENT_DIR, 'task.md');
const LOG_PATH = path.join(AGENT_DIR, 'worker.log');
const IS_WIN = process.platform === 'win32';

const CLI_PROFILES = {
  gemini: {
    fastModel: 'gemini-2.5-flash',
    smartModel: 'gemini-2.5-pro',
    buildArgs: (model) => ['-m', model, '--yolo'],
  },
  codex: {
    fastModel: 'o4-mini',
    smartModel: 'o3',
    buildArgs: (model) => ['exec', '-m', model, '--full-auto', '-'],
  },
  claude: {
    fastModel: 'haiku',
    smartModel: 'sonnet',
    buildArgs: (model) => ['-p', '--model', model, '--dangerously-skip-permissions'],
  },
  ollama: {
    fastModel: 'qwen2.5-coder:7b',
    smartModel: 'qwen2.5-coder:32b',
    buildArgs: (model) => ['run', model],
  },
};

function commandExists(cmd) {
  const probe = IS_WIN ? 'where' : 'which';
  const res = spawnSync(probe, [cmd], { encoding: 'utf8', stdio: 'ignore' });
  return res.status === 0;
}

function resolveWorkerCli() {
  const preferred = (process.env.WORKER_CLI || '').trim().toLowerCase();
  if (preferred) {
    if (!CLI_PROFILES[preferred]) {
      return { error: `不支援的 WORKER_CLI="${preferred}"，可用值：${Object.keys(CLI_PROFILES).join(', ')}` };
    }
    if (!commandExists(preferred)) {
      return { error: `指定的 CLI 工具 "${preferred}" 未安裝或不在 PATH 中。` };
    }
    return { cli: preferred };
  }

  for (const name of Object.keys(CLI_PROFILES)) {
    if (commandExists(name)) {
      return { cli: name };
    }
  }
  return {
    error: '本機未偵測到可用的 AI CLI Worker（已檢查：gemini, codex, claude, ollama）。請先安裝任一工具後重試。',
  };
}

function parseTier(argv) {
  if (argv.includes('--smart')) return 'smart';
  return 'fast';
}

function printLastLogLines(limit = 20) {
  if (!fs.existsSync(LOG_PATH)) return;
  const content = fs.readFileSync(LOG_PATH, 'utf8');
  const lines = content.replace(/\r\n/g, '\n').split('\n');
  while (lines.length > 0 && lines[lines.length - 1] === '') {
    lines.pop();
  }
  const tail = lines.slice(-limit);
  if (tail.length > 0) {
    console.error(`--- .agent/worker.log 最後 ${tail.length} 行 ---`);
    console.error(tail.join('\n'));
  }
}

function main() {
  const tier = parseTier(process.argv.slice(2));

  if (!fs.existsSync(AGENT_DIR)) {
    fs.mkdirSync(AGENT_DIR, { recursive: true });
  }

  if (!fs.existsSync(TASK_PATH)) {
    console.error(`[dispatch] 找不到任務檔：${TASK_PATH}`);
    process.exit(1);
  }

  const taskPrompt = fs.readFileSync(TASK_PATH, 'utf8').trim();
  if (!taskPrompt) {
    console.error('[dispatch] .agent/task.md 內容為空，已中止派工。');
    process.exit(1);
  }

  const resolved = resolveWorkerCli();
  if (resolved.error) {
    console.error(`[dispatch] ${resolved.error}`);
    process.exit(1);
  }

  const { cli } = resolved;
  const profile = CLI_PROFILES[cli];
  const model =
    tier === 'smart'
      ? (process.env.WORKER_SMART_MODEL || profile.smartModel)
      : (process.env.WORKER_FAST_MODEL || profile.fastModel);
  const args = profile.buildArgs(model);

  const startedAt = new Date().toISOString();
  const result = spawnSync(cli, args, {
    cwd: ROOT,
    input: `${taskPrompt}\n`,
    encoding: 'utf8',
    shell: IS_WIN,
    maxBuffer: 50 * 1024 * 1024,
  });

  const finishedAt = new Date().toISOString();
  const logSections = [
    `=== DISPATCH LOG ===`,
    `CLI: ${cli}`,
    `TIER: --${tier}`,
    `MODEL: ${model}`,
    `STARTED: ${startedAt}`,
    `FINISHED: ${finishedAt}`,
    `EXIT_CODE: ${result.status ?? 'null'}`,
    result.error ? `SPAWN_ERROR: ${result.error.message}` : '',
    `--- STDOUT ---`,
    result.stdout || '',
    `--- STDERR ---`,
    result.stderr || '',
  ].filter((part) => part !== undefined);

  fs.writeFileSync(LOG_PATH, logSections.join('\n'), 'utf8');

  if (result.error || result.status !== 0) {
    console.error(`[dispatch] Worker 執行失敗（cli=${cli}, tier=--${tier}, exit=${result.status ?? 'error'}）`);
    printLastLogLines(20);
    process.exit(result.status && result.status !== 0 ? result.status : 1);
  }

  console.log(`[dispatch] 完成（cli=${cli}, tier=--${tier}, model=${model}）`);
  const diffRes = spawnSync('git', ['diff', '--stat'], {
    cwd: ROOT,
    encoding: 'utf8',
  });

  const diffOut = (diffRes.stdout || '').trim();
  if (diffOut) {
    console.log(diffOut);
  } else {
    console.log('(無工作區追蹤檔案變更)');
  }
}

main();
