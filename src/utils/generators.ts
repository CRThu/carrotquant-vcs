const NEUTRAL_ADJECTIVES = [
  'silent', 'swift', 'bold', 'bright', 'calm', 'cosmic', 'crystal', 'epic',
  'golden', 'grand', 'hyper', 'lucid', 'lunar', 'noble', 'prime', 'pure',
  'rapid', 'sharp', 'solar', 'stellar', 'vivid', 'vital', 'amber', 'frost',
  'shadow', 'radiant', 'nexus', 'sonic', 'blaze', 'alpha', 'vector'
];

const NEUTRAL_NOUNS = [
  'atlas', 'beacon', 'comet', 'delta', 'echo', 'falcon', 'harbor', 'haven',
  'matrix', 'nexus', 'orbit', 'origin', 'peak', 'phoenix', 'pulsar', 'radar',
  'runner', 'scout', 'signal', 'spark', 'summit', 'vector', 'vertex', 'vortex', 'wave',
  'core', 'quest', 'pilot', 'strata', 'horizon', 'prism', 'vessel'
];

/**
 * 随机生成两两组合的中立代号（形容词_名词）
 * 保持完全的业务中立，避免对特定量化策略或指标产生先验偏见
 */
export const generateNeutralCode = (): string => {
  const adj = NEUTRAL_ADJECTIVES[Math.floor(Math.random() * NEUTRAL_ADJECTIVES.length)];
  const noun = NEUTRAL_NOUNS[Math.floor(Math.random() * NEUTRAL_NOUNS.length)];
  return `${adj}_${noun}`;
};
