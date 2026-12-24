import { VersionMeta } from '../types';

/** 单点版本搜索匹配谓词（Header 下拉与 DAG 画布共享，统一 trim 与大小写规范） */
export function matchesVersionSearch(
  id: string,
  meta: Pick<VersionMeta, 'name' | 'branch' | 'title' | 'summary'> | undefined,
  rawQuery: string
): boolean {
  const q = rawQuery.trim().toLowerCase();
  if (!q) return true;
  return (
    id.toLowerCase().includes(q) ||
    (meta?.name || '').toLowerCase().includes(q) ||
    (meta?.branch || '').toLowerCase().includes(q) ||
    (meta?.title || '').toLowerCase().includes(q) ||
    (meta?.summary || '').toLowerCase().includes(q)
  );
}

/** 拼接版本物理目录路径 */
export function formatVersionPath(
  wsPath: string | null | undefined,
  dirName: string | undefined,
  versionId: string
): string {
  const leaf = dirName || versionId;
  return wsPath ? `${wsPath.replace(/[\\/]+$/, '')}/${leaf}` : leaf;
}
