import { describe, it, expect } from 'vitest';
import { extractErrorMessage } from '../api/client';

describe('API Client Error Extraction', () => {
  it('should extract error message from response.data.error', () => {
    const err = {
      response: {
        data: {
          error: '版本已被锁定（软锁）',
          code: 'VERSION_LOCKED',
        },
      },
    };
    expect(extractErrorMessage(err)).toBe('版本已被锁定（软锁）');
  });

  it('should fallback to err.message if no response.data.error', () => {
    const err = new Error('网络连接超时');
    expect(extractErrorMessage(err)).toBe('网络连接超时');
  });

  it('should return default message for unknown errors', () => {
    expect(extractErrorMessage({})).toBe('未知网络或服务器错误');
  });
});
