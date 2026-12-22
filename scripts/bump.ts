/**
 * CarrotQuant VCS - 统一版本号递增脚本 (scripts/bump.ts)
 * SSOT：以 package.json 当前版本为基准，同步更新 Cargo.toml / tauri.conf.json / Cargo.lock / 文档示例。
 * 用法：bun run bump <patch|minor|major|X.Y.Z>
 */

import fs from 'node:fs';
import path from 'node:path';

const ROOT = path.resolve(import.meta.dir, '..');
const SEMVER_RE = /^(\d+)\.(\d+)\.(\d+)$/;

interface TargetFile {
  relPath: string;
  pattern: (current: string) => RegExp;
  replacement: (next: string) => string;
}

const TARGETS: TargetFile[] = [
  {
    relPath: 'package.json',
    pattern: (v) => new RegExp(`("version":\\s*")${escapeRegExp(v)}(")`),
    replacement: (v) => `$1${v}$2`,
  },
  {
    relPath: 'src-tauri/Cargo.toml',
    pattern: (v) => new RegExp(`(^version\\s*=\\s*")${escapeRegExp(v)}(")`, 'm'),
    replacement: (v) => `$1${v}$2`,
  },
  {
    relPath: 'src-tauri/tauri.conf.json',
    pattern: (v) => new RegExp(`("version":\\s*")${escapeRegExp(v)}(")`),
    replacement: (v) => `$1${v}$2`,
  },
  {
    relPath: 'src-tauri/Cargo.lock',
    pattern: (v) =>
      new RegExp(`(name\\s*=\\s*"carrotquant-vcs"\\r?\\nversion\\s*=\\s*")${escapeRegExp(v)}(")`),
    replacement: (v) => `$1${v}$2`,
  },
  {
    relPath: 'docs/api_reference.md',
    pattern: (v) =>
      new RegExp(`("status":\\s*"ok",\\s*\\r?\\n\\s*"version":\\s*")${escapeRegExp(v)}(")`),
    replacement: (v) => `$1${v}$2`,
  },
];

function escapeRegExp(s: string): string {
  return s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
}

function resolveNextVersion(current: string, arg: string): string {
  const m = SEMVER_RE.exec(current);
  if (!m) {
    throw new Error(`package.json 当前版本号不是合法 X.Y.Z: ${current}`);
  }
  let major = Number(m[1]);
  let minor = Number(m[2]);
  let patch = Number(m[3]);

  if (arg === 'major') return `${major + 1}.0.0`;
  if (arg === 'minor') return `${major}.${minor + 1}.0`;
  if (arg === 'patch') return `${major}.${minor}.${patch + 1}`;
  if (SEMVER_RE.test(arg)) return arg;

  throw new Error(`无效参数 "${arg}"，请传入 patch | minor | major | X.Y.Z`);
}

function main(): void {
  const arg = process.argv[2];
  if (!arg) {
    console.error('用法: bun run bump <patch|minor|major|X.Y.Z>');
    process.exit(1);
  }

  const pkgPath = path.join(ROOT, 'package.json');
  const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
  const current = String(pkg.version ?? '');
  const next = resolveNextVersion(current, arg);

  if (next === current) {
    throw new Error(`目标版本与当前版本相同: ${current}`);
  }

  // 先全量校验匹配，防止部分文件版本漂移导致半更新状态
  const planned = TARGETS.map((t) => {
    const absPath = path.join(ROOT, t.relPath);
    const content = fs.readFileSync(absPath, 'utf8');
    const re = t.pattern(current);
    if (!re.test(content)) {
      throw new Error(`未在 ${t.relPath} 中找到期望版本号 "${current}"，已中止更新`);
    }
    return {
      absPath,
      relPath: t.relPath,
      updated: content.replace(re, t.replacement(next)),
    };
  });

  for (const item of planned) {
    fs.writeFileSync(item.absPath, item.updated, 'utf8');
    console.log(`Updated ${item.relPath}: ${current} -> ${next}`);
  }
  console.log(`\nDone! Ready for release tag: v${next}`);
}

main();
