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

  it('returns canonical emerald for main and master branches', () => {
    const mainDef = getBranchColorDef('main');
    const masterDef = getBranchColorDef('master');
    const undefinedDef = getBranchColorDef(undefined);

    expect(mainDef.hex).toBe('#10b981');
    expect(masterDef.hex).toBe('#10b981');
    expect(undefinedDef.hex).toBe('#10b981');

    expect(getBranchBadgeClass('main')).toContain('text-emerald-300');
    expect(getBranchHexColor('main')).toBe('#10b981');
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

    // Each branch has a distinct color
    const hexes = [alphaDef.hex, betaDef.hex, gammaDef.hex, deltaDef.hex, prodDef.hex];
    const uniqueHexes = new Set(hexes);
    expect(uniqueHexes.size).toBe(5);
  });

  it('provides modern translucent pure-color fills and crisp strokes for minimap nodes', () => {
    registerBranches(['main', 'feature/alpha']);

    // Normal node
    const fill = getMiniMapNodeFill('feature/alpha', false, false);
    const stroke = getMiniMapNodeStroke('feature/alpha', false, false);
    expect(fill).toContain('rgba(');
    expect(stroke).toMatch(/^#[0-9a-fA-F]{6}$/);

    // Selected node
    expect(getMiniMapNodeFill('main', true, false)).toBe('#38bdf8');
    expect(getMiniMapNodeStroke('main', true, false)).toBe('#ffffff');

    // Active node
    expect(getMiniMapNodeFill('main', false, true)).toContain('rgba(16, 185, 129');
    expect(getMiniMapNodeStroke('main', false, true)).toBe('#34d399');
  });
});
