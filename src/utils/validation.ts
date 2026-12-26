/** 版本物理目录名合法性校验（单一事实来源；禁止保留引用名 HEAD / v{N}） */
export const VERSION_NAME_REGEX = /^[a-zA-Z0-9_-]+$/;
export const RESERVED_REF_REGEX = /^(?:head|v\d+)$/i;

export function isReservedRefName(raw: string): boolean {
  return RESERVED_REF_REGEX.test(raw);
}

export function validateVersionName(raw: string, label = '目录名'): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return `${label}不能为空`;
  }
  if (!VERSION_NAME_REGEX.test(trimmed)) {
    return `${label}仅支持英文字母、数字、下划线(_)与短横线(-)`;
  }
  if (isReservedRefName(trimmed)) {
    return `${label}不能使用保留引用名 HEAD 或 v{N}`;
  }
  return null;
}
