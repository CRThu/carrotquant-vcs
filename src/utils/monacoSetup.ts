import { loader } from '@monaco-editor/react';
import * as monaco from 'monaco-editor/esm/vs/editor/editor.api';
import editorWorker from 'monaco-editor/esm/vs/editor/editor.worker?worker';
import jsonWorker from 'monaco-editor/esm/vs/language/json/json.worker?worker';
import 'monaco-editor/esm/vs/language/json/monaco.contribution';
import 'monaco-editor/esm/vs/base/browser/ui/codicons/codiconStyles';
// 官方全量轻量词法高亮入口（免手动维护语言列表，且不引入重型 TS/CSS/HTML 语言服务 Worker）
import 'monaco-editor/esm/vs/basic-languages/monaco.contribution';

let configured = false;

/**
 * 复用 Monaco 官方语言注册表按文件名/扩展名解析高亮语言，免维护前后端手工映射表
 */
export function resolveMonacoLanguage(filename?: string, fallback?: string): string {
  if (filename) {
    const base = filename.split(/[\\/]/).pop()?.toLowerCase() ?? '';
    const dotIdx = base.lastIndexOf('.');
    const ext = dotIdx >= 0 ? base.slice(dotIdx) : '';
    const langs = monaco.languages.getLanguages();
    const hit = langs.find(
      (l) =>
        l.filenames?.some((f) => f.toLowerCase() === base) ||
        (ext && l.extensions?.some((e) => e.toLowerCase() === ext))
    );
    if (hit) return hit.id;
  }
  return fallback || 'plaintext';
}

/**
 * 绑定本地 monaco-editor 与基础/JSON Worker，彻底禁用远程 CDN 动态加载
 */
export function configureLocalMonaco(): void {
  if (configured) return;
  configured = true;

  if (typeof self !== 'undefined') {
    (self as typeof globalThis & { MonacoEnvironment?: monaco.Environment }).MonacoEnvironment = {
      getWorker(_workerId: string, label: string) {
        if (label === 'json') return new jsonWorker();
        return new editorWorker();
      },
    };
  }

  loader.config({ monaco });
}
