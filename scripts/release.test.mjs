// 賽季版號發布腳本單元測試：node scripts/release.test.mjs
import assert from 'node:assert/strict';
import {
  buildReleaseNotes,
  collectMinVersion,
  computeNextVersion,
  findLatestTag,
  normalizeRepoUrl,
  parseCommit,
  parseSeasonMajor,
} from './release.mjs';

let passed = 0;
function test(name, fn) {
  fn();
  passed += 1;
  console.log(`ok - ${name}`);
}

const c = (subject, body = '', hash = 'abcdef1234567890') => parseCommit({ hash, subject, body });

test('parseSeasonMajor 解析 SS14', () => {
  assert.equal(parseSeasonMajor('pub const CURRENT_SEASON: &str = "SS14";'), 14);
  assert.throws(() => parseSeasonMajor('pub const CURRENT_SEASON: &str = "S14";'));
});

test('findLatestTag 以數字比較且忽略非正式 Tag', () => {
  const t = findLatestTag(['v1.9.0', 'v1.11.0', 'v1.10.0', 'v2.0.0-rc.1', 'foo', '']);
  assert.equal(t.tag, 'v1.11.0');
  assert.equal(findLatestTag([]), null);
});

test('parseCommit 辨識 scope 與 BREAKING CHANGE', () => {
  const a = c('feat(ui): 新增更新彈窗');
  assert.equal(a.type, 'feat');
  assert.equal(a.scope, 'ui');
  assert.equal(a.breaking, false);
  assert.equal(c('refactor!: 重寫').breaking, true);
  assert.equal(c('fix: x', 'BREAKING CHANGE: y').breaking, true);
  assert.equal(c('Merge branch x').type, null);
});

test('換賽季（1.11.0 → SS14）直接起算 14.0.0', () => {
  const latest = findLatestTag(['v1.11.0']);
  assert.equal(computeNextVersion({ season: 14, latest, commits: [c('chore: x')] }), '14.0.0');
  assert.equal(computeNextVersion({ season: 15, latest: findLatestTag(['v14.3.2']), commits: [c('docs: x')] }), '15.0.0');
});

test('同賽季：feat→minor、fix/perf→patch、BREAKING 僅 minor', () => {
  const latest = findLatestTag(['v14.2.3']);
  assert.equal(computeNextVersion({ season: 14, latest, commits: [c('fix: a')] }), '14.2.4');
  assert.equal(computeNextVersion({ season: 14, latest, commits: [c('perf: a')] }), '14.2.4');
  assert.equal(computeNextVersion({ season: 14, latest, commits: [c('fix: a'), c('feat: b')] }), '14.3.0');
  assert.equal(computeNextVersion({ season: 14, latest, commits: [c('feat!: b')] }), '14.3.0');
  assert.equal(computeNextVersion({ season: 14, latest, commits: [c('chore: a'), c('docs: b')] }), null);
  assert.equal(computeNextVersion({ season: 14, latest, commits: [] }), null);
});

test('賽季小於最新 Tag 主版號時報錯', () => {
  assert.throws(() => computeNextVersion({ season: 13, latest: findLatestTag(['v14.0.0']), commits: [c('fix: a')] }));
});

test('沒有任何 Tag 時從賽季起算', () => {
  assert.equal(computeNextVersion({ season: 14, latest: null, commits: [c('feat: a')] }), '14.0.0');
});

test('collectMinVersion 取最高門檻', () => {
  const commits = [c('fix: a', 'MIN_VERSION: 14.0.1'), c('feat: b', 'min_version：v14.2'), c('docs: c')];
  assert.equal(collectMinVersion(commits), '14.2.0');
  assert.equal(collectMinVersion([c('fix: a')]), null);
});

test('buildReleaseNotes 分區、連結與 MIN_VERSION', () => {
  const notes = buildReleaseNotes({
    version: '14.0.0',
    previousTag: 'v1.11.0',
    commits: [c('feat(ui): 新增更新', '說明內文'), c('fix: 修正'), c('chore: 整理')],
    repoUrl: 'https://github.com/hengjiahu/TOB',
    date: '2026-12-24',
    minVersion: '14.0.0',
  });
  assert.match(notes, /^## \[14\.0\.0\]\(https:\/\/github\.com\/hengjiahu\/TOB\/compare\/v1\.11\.0\.\.\.v14\.0\.0\) \(2026-12-24\)/);
  assert.match(notes, /### ✨ 新功能\n\n\* \*\*ui:\*\* 新增更新 \(\[abcdef1\]/);
  assert.match(notes, /### 🐛 問題修正/);
  assert.match(notes, /### 🔧 維護與整理/);
  assert.match(notes, /說明內文/);
  assert.match(notes, /MIN_VERSION: 14\.0\.0\n$/);
});

test('normalizeRepoUrl 轉換 SSH remote', () => {
  assert.equal(normalizeRepoUrl('git@github.com:hengjiahu/TOB.git'), 'https://github.com/hengjiahu/TOB');
  assert.equal(normalizeRepoUrl('https://github.com/hengjiahu/TOB.git'), 'https://github.com/hengjiahu/TOB');
});

console.log(`\n${passed} tests passed`);
