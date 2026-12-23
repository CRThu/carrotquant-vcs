/** 策略版本物理目录名合法性校验（单一事实来源） */
export const VERSION_NAME_REGEX = /^[a-zA-Z0-9_-]+$/;

export function validateVersionName(raw: string, label = '策略名称'): string | null {
  const trimmed = raw.trim();
  if (!trimmed) {
    return `${label}不能为空`;
  }
  if (!VERSION_NAME_REGEX.test(trimmed)) {
    return `${label}仅支持英文字母、数字、下划线(_)与短横线(-)`;
  }
  return null;
}
