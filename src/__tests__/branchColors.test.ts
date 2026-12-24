import { describe, it, expect, beforeEach } from 'vitest';
import {
  getBranchColorDef,
  getBranchBadgeClass,
  getBranchHexColor,
  getMiniMapNodeFill,
  getMiniMapNodeStroke,
  registerBranches,
  resetBranchColorRegistry,
  BRANCH_PALETTE,
} from '../utils/branchColors';

describe('Branch Colors Utility Suite (Dynamic SSOT Registry)', () => {
  beforeEach(() => {
    resetBranchColorRegistry();
  });

  it('returns canonical green dot for main and master branches', () => {
    const mainDef = getBranchColorDef('main');
    const masterDef = getBranchColorDef('master');
    const undefinedDef = getBranchColorDef(undefined);

    expect(mainDef.hex).toBe(BRANCH_PALETTE[0].hex);
    expect(masterDef.hex).toBe(BRANCH_PALETTE[0].hex);
    expect(undefinedDef.hex).toBe(BRANCH_PALETTE[0].hex);

    expect(getBranchBadgeClass('main')).toContain('border-line');
    expect(getBranchHexColor('main')).toBe(BRANCH_PALETTE[0].hex);
  });

  it('sequentially allocates distinct palette colors across registered branches without collision', () => {
    const branches = ['main', 'feature/alpha', 'feature/beta', 'feature/gamma', 'feature/delta', 'prod'];
    registerBranches(branches);

    const alphaDef = getBranchColorDef('feature/alpha');
    const betaDef = getBranchColorDef('feature/beta');
    const gammaDef = getBranchColorDef('feature/gamma');
    const deltaDef = getBranchColorDef('feature/delta');
    const prodDef = getBranchColorDef('prod');

    expect(alphaDef.hex).toBe(BRANCH_PALETTE[1].hex);
    expect(betaDef.hex).toBe(BRANCH_PALETTE[2].hex);
    expect(gammaDef.hex).toBe(BRANCH_PALETTE[3].hex);
    expect(deltaDef.hex).toBe(BRANCH_PALETTE[4].hex);
    expect(prodDef.hex).toBe(BRANCH_PALETTE[5].hex);

    const uniqueHexes = new Set([alphaDef.hex, betaDef.hex, gammaDef.hex, deltaDef.hex, prodDef.hex]);
    expect(uniqueHexes.size).toBe(5);
  });

  it('provides semantic fills and strokes for minimap nodes', () => {
    registerBranches(['main', 'feature/alpha']);

    const fill = getMiniMapNodeFill('feature/alpha', false, false);
    const stroke = getMiniMapNodeStroke('feature/alpha', false, false);
    expect(fill).toContain('rgba(');
    expect(stroke).toMatch(/^#[0-9a-fA-F]{6}$/);

    expect(getMiniMapNodeFill('main', true, false)).toBe('var(--accent)');
    expect(getMiniMapNodeStroke('main', true, false)).toBe('var(--text-primary)');

    expect(getMiniMapNodeFill('main', false, true)).toBe('var(--good-fg)');
    expect(getMiniMapNodeStroke('main', false, true)).toBe('var(--good-fg)');
  });
});
