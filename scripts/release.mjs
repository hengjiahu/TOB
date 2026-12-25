#!/usr/bin/env node
/**
 * 賽季版號發布腳本（取代 semantic-release）。
 *
 * 版號規則：`<賽季>.<minor>.<patch>`
 *   - 主版號固定等於 `tli-desktop-rust/src/season.rs` 的 `CURRENT_SEASON`（例如 SS14 → 14）。
 *   - `feat` → minor +1；`fix` / `perf` → patch +1；BREAKING CHANGE 亦僅 minor +1（主版號保留給賽季）。
 *   - 賽季大於上一個 Tag 的主版號時，直接從 `<賽季>.0.0` 起算。
 *   - 提交內文寫 `MIN_VERSION: x.y.z` 時，會自動寫入 Release Notes 末尾，供程式內強制更新判斷。
 *
 * 用法：
 *   node scripts/release.mjs             # 預設 dry-run：只印出下一版號與 Release Notes
 *   node scripts/release.mjs --publish   # 僅限 GitHub Actions：編譯、建立 Tag 並發布 GitHub Release
 *
 * 相容 Node 16+，無外部相依套件。
 */

import { execFileSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '..');
const SEASON_RS = path.join(REPO_ROOT, 'tli-desktop-rust', 'src', 'season.rs');
const ASSETS_DIR = path.join(REPO_ROOT, 'release-assets');

/** Release Notes 分區（順序即顯示順序）。 */
export const SECTIONS = [
  { type: 'feat', section: '✨ 新功能' },
  { type: 'fix', section: '🐛 問題修正' },
  { type: 'perf', section: '⚡ 效能優化' },
  { type: 'refactor', section: '♻️ 重構' },
  { type: 'docs', section: '📝 文件' },
  { type: 'test', section: '✅ 測試' },
  { type: 'chore', section: '🔧 維護與整理' },
  { type: 'build', section: '📦 建置' },
  { type: 'ci', section: '🤖 CI/CD' },
];

const BUMP_RANK = { none: 0, patch: 1, minor: 2 };

// ---------------------------------------------------------------------------
// 純函式（可單元測試）
// ---------------------------------------------------------------------------

/** 從 season.rs 內容解析賽季數字（`SS14` → 14）。 */
export function parseSeasonMajor(seasonRsSource) {
  const m = /pub\s+const\s+CURRENT_SEASON\s*:\s*&str\s*=\s*"SS(\d+)"/.exec(seasonRsSource);
  if (!m) throw new Error('無法從 season.rs 解析 CURRENT_SEASON（預期格式 "SS<數字>"）');
  return Number(m[1]);
}

/** 解析 `vX.Y.Z` 正式版 Tag；非正式格式回傳 null。 */
export function parseTag(tag) {
  const m = /^v(\d+)\.(\d+)\.(\d+)$/.exec(String(tag).trim());
  if (!m) return null;
  return { tag: String(tag).trim(), major: Number(m[1]), minor: Number(m[2]), patch: Number(m[3]) };
}

export function compareVersions(a, b) {
  return a.major - b.major || a.minor - b.minor || a.patch - b.patch;
}

/** 從 Tag 清單挑出最高的正式版。 */
export function findLatestTag(tags) {
  return tags
    .map(parseTag)
    .filter(Boolean)
    .sort(compareVersions)
    .pop() || null;
}

/** 解析 Conventional Commit。 */
export function parseCommit({ hash, subject, body }) {
  const m = /^(\w+)(?:\(([^)]*)\))?(!)?:\s*(.+)$/.exec(subject.trim());
  const text = body || '';
  const breaking = Boolean(m && m[3]) || /^BREAKING[ -]CHANGE:/m.test(text);
  return {
    hash,
    subject: subject.trim(),
    body: text.trim(),
    type: m ? m[1].toLowerCase() : null,
    scope: m && m[2] ? m[2].trim() : null,
    description: m ? m[4].trim() : subject.trim(),
    breaking,
  };
}

/** 單一提交對應的版號遞增等級（主版號保留給賽季，因此最高只到 minor）。 */
export function bumpForCommit(c) {
  if (c.breaking || c.type === 'feat') return 'minor';
  if (c.type === 'fix' || c.type === 'perf') return 'patch';
  return 'none';
}

/** 依賽季與上一版計算下一個版號；不需發布時回傳 null。 */
export function computeNextVersion({ season, latest, commits }) {
  if (!commits.length) return null;
  if (!latest || season > latest.major) return `${season}.0.0`;
  if (season < latest.major) {
    throw new Error(
      `season.rs 的賽季 SS${season} 小於最新 Tag ${latest.tag} 的主版號，請確認 CURRENT_SEASON 是否正確`
    );
  }
  const bump = commits
    .map(bumpForCommit)
    .reduce((acc, b) => (BUMP_RANK[b] > BUMP_RANK[acc] ? b : acc), 'none');
  if (bump === 'minor') return `${latest.major}.${latest.minor + 1}.0`;
  if (bump === 'patch') return `${latest.major}.${latest.minor}.${latest.patch + 1}`;
  return null;
}

/** 從提交內文收集最高的 `MIN_VERSION: x.y.z`。 */
export function collectMinVersion(commits) {
  let best = null;
  for (const c of commits) {
    const re = /MIN_VERSION\s*[:：=]\s*[vV]?(\d+)(?:\.(\d+))?(?:\.(\d+))?/gi;
    let m;
    while ((m = re.exec(`${c.subject}\n${c.body}`))) {
      const v = { major: Number(m[1]), minor: Number(m[2] || 0), patch: Number(m[3] || 0) };
      if (!best || compareVersions(v, best) > 0) best = v;
    }
  }
  return best ? `${best.major}.${best.minor}.${best.patch}` : null;
}

/** 產生 Release Notes（Markdown）。 */
export function buildReleaseNotes({ version, previousTag, commits, repoUrl, date, minVersion }) {
  const tag = `v${version}`;
  const header = previousTag && repoUrl
    ? `## [${version}](${repoUrl}/compare/${previousTag}...${tag}) (${date})`
    : `## ${version} (${date})`;
  const lines = [header, ''];

  const breaking = commits.filter((c) => c.breaking);
  if (breaking.length) {
    lines.push('### ⚠ 重大變更', '');
    for (const c of breaking) lines.push(`* ${c.description}`);
    lines.push('');
  }

  for (const { type, section } of SECTIONS) {
    const items = commits.filter((c) => c.type === type);
    if (!items.length) continue;
    lines.push(`### ${section}`, '');
    for (const c of items) {
      const scope = c.scope ? ` **${c.scope}:**` : '';
      const link = repoUrl ? ` ([${c.hash.slice(0, 7)}](${repoUrl}/commit/${c.hash}))` : '';
      lines.push(`*${scope} ${c.description}${link}`);
      if (c.body) {
        lines.push('', c.body, '');
      }
    }
    lines.push('');
  }

  if (minVersion) lines.push('', `MIN_VERSION: ${minVersion}`);
  return lines.join('\n').replace(/\n{3,}/g, '\n\n').trim() + '\n';
}

/** 將 git remote URL 轉為 https 網址。 */
export function normalizeRepoUrl(remote) {
  const r = String(remote || '').trim().replace(/\.git$/, '');
  const ssh = /^git@([^:]+):(.+)$/.exec(r);
  if (ssh) return `https://${ssh[1]}/${ssh[2]}`;
  return r.replace(/^ssh:\/\/git@/, 'https://');
}

// ---------------------------------------------------------------------------
// 副作用（git / 編譯 / gh）
// ---------------------------------------------------------------------------

function run(cmd, args, opts = {}) {
  return execFileSync(cmd, args, {
    cwd: REPO_ROOT,
    encoding: 'utf8',
    stdio: opts.inherit ? 'inherit' : ['ignore', 'pipe', 'inherit'],
    env: { ...process.env, ...(opts.env || {}) },
  });
}

function git(args) {
  return run('git', ['-c', 'i18n.logOutputEncoding=UTF-8', ...args]).trim();
}

function readCommits(range) {
  const args = ['log', '--no-merges', '--format=%H%x1f%s%x1f%b%x1e'];
  if (range) args.push(range);
  const raw = git(args);
  return raw
    .split('\x1e')
    .map((rec) => rec.replace(/^\s+/, ''))
    .filter(Boolean)
    .map((rec) => {
      const [hash, subject = '', body = ''] = rec.split('\x1f');
      return parseCommit({ hash: hash.trim(), subject, body });
    })
    .reverse(); // 由舊到新
}

function resolveRepoUrl() {
  if (process.env.GITHUB_REPOSITORY) {
    const server = process.env.GITHUB_SERVER_URL || 'https://github.com';
    return `${server}/${process.env.GITHUB_REPOSITORY}`;
  }
  try {
    return normalizeRepoUrl(git(['remote', 'get-url', 'origin']));
  } catch {
    return null;
  }
}

function setOutput(key, value) {
  if (process.env.GITHUB_OUTPUT) {
    fs.appendFileSync(process.env.GITHUB_OUTPUT, `${key}=${value}\n`);
  }
}

function main() {
  const publish = process.argv.includes('--publish');
  if (publish && process.env.GITHUB_ACTIONS !== 'true') {
    throw new Error('--publish 僅允許在 GitHub Actions 執行（本地嚴禁手動建立 Tag 與發布）');
  }

  const season = parseSeasonMajor(fs.readFileSync(SEASON_RS, 'utf8'));
  const latest = findLatestTag(git(['tag', '--merged', 'HEAD', '--list', 'v*']).split(/\r?\n/));
  const commits = readCommits(latest ? `${latest.tag}..HEAD` : null);
  console.log(`==> 賽季：SS${season}；最新 Tag：${latest ? latest.tag : '（無）'}；待發布提交：${commits.length} 筆`);

  const version = computeNextVersion({ season, latest, commits });
  if (!version) {
    console.log('==> 沒有需要發布的變更（無 feat / fix / perf 或賽季未變動），略過發布。');
    setOutput('released', 'false');
    return;
  }

  const tag = `v${version}`;
  const repoUrl = resolveRepoUrl();
  const notes = buildReleaseNotes({
    version,
    previousTag: latest ? latest.tag : null,
    commits,
    repoUrl,
    date: new Date().toISOString().slice(0, 10),
    minVersion: collectMinVersion(commits),
  });
  console.log(`==> 下一版：${tag}\n`);
  console.log(notes);

  if (!publish) {
    console.log('==> dry-run 模式，未編譯、未建立 Tag。');
    return;
  }

  // 1. 測試 + 編譯 + 產生 .exe 與 .sha256（失敗則不建立 Tag）
  const shell = process.platform === 'win32' ? 'pwsh' : 'pwsh';
  run(shell, ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'scripts/ci-build-release.ps1', '-Version', version], {
    inherit: true,
  });
  const exeName = `tli-assistant-v${version}-windows-x64.exe`;
  const exePath = path.join(ASSETS_DIR, exeName);
  const shaPath = `${exePath}.sha256`;
  for (const p of [exePath, shaPath]) {
    if (!fs.existsSync(p)) throw new Error(`找不到發布資產：${p}`);
  }

  // 2. 將 ci-build-release.ps1 同步後的 Cargo.toml / Cargo.lock 寫回分支（帶 [skip ci] 防重複觸發）
  let head = git(['rev-parse', 'HEAD']);
  const dirtyCargo = git([
    'status',
    '--porcelain',
    'tli-desktop-rust/Cargo.toml',
    'tli-desktop-rust/Cargo.lock',
  ]);
  let tagTarget = head;
  if (dirtyCargo) {
    try {
      git(['config', 'user.name', 'github-actions[bot]']);
      git(['config', 'user.email', '41898282+github-actions[bot]@users.noreply.github.com']);
      git(['add', 'tli-desktop-rust/Cargo.toml', 'tli-desktop-rust/Cargo.lock']);
      git(['commit', '-m', `chore(release): 同步 Cargo.toml 版本號至 ${tag} [skip ci]`]);
      git(['push', 'origin', 'HEAD']);
      tagTarget = git(['rev-parse', 'HEAD']);
      console.log(`==> 已將 Cargo.toml / Cargo.lock 版本號 ${version} 同步回分支`);
    } catch (err) {
      console.warn(`==> 無法自動推送 Cargo.toml 版本同步提交（${err.message}），將改以原 HEAD 建立 Tag`);
      try {
        git(['reset', '--hard', head]);
      } catch {
        /* 盡力復原 */
      }
      tagTarget = head;
    }
  }

  // 3. 建立並推送 Tag
  git(['tag', tag, tagTarget]);
  git(['push', 'origin', `refs/tags/${tag}`]);

  // 3. 建立 GitHub Release 並上傳資產；失敗時回收 Tag
  const notesFile = path.join(os.tmpdir(), `release-notes-${version}.md`);
  fs.writeFileSync(notesFile, notes, 'utf8');
  try {
    run(
      'gh',
      [
        'release', 'create', tag,
        `${exePath}#火炬之光：無限 BD 模擬器 (Windows x64 .exe)`,
        `${shaPath}#Windows x64 .exe SHA-256 校驗碼`,
        '--title', tag,
        '--notes-file', notesFile,
        '--verify-tag',
        '--latest',
      ],
      { inherit: true, env: { GH_TOKEN: process.env.GH_TOKEN || process.env.GITHUB_TOKEN || '' } }
    );
  } catch (err) {
    console.error(`==> 建立 GitHub Release 失敗，回收 Tag ${tag}`);
    try {
      git(['push', 'origin', '--delete', `refs/tags/${tag}`]);
      git(['tag', '-d', tag]);
    } catch {
      /* 盡力回收 */
    }
    throw err;
  }

  setOutput('released', 'true');
  setOutput('version', version);
  console.log(`==> 已發布 ${tag}`);
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    main();
  } catch (err) {
    console.error(`[release] ${err.message}`);
    process.exit(1);
  }
}
