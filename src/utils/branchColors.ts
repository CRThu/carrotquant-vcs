export interface BranchColorDef {
  hex: string;
  minimapFill: string;
  minimapStroke: string;
}

// 收敛为 6 个低饱和度语义区分色：仅作分支圆点与小地图着色，保持画布清爽克制
export const BRANCH_PALETTE: BranchColorDef[] = [
  { hex: '#2ea043', minimapFill: 'rgba(46, 160, 67, 0.75)', minimapStroke: '#2ea043' },   // 0: main/master (Green)
  { hex: '#3b82f6', minimapFill: 'rgba(59, 130, 246, 0.72)', minimapStroke: '#3b82f6' },  // 1: Blue
  { hex: '#0891b2', minimapFill: 'rgba(8, 145, 178, 0.72)', minimapStroke: '#0891b2' },   // 2: Teal/Cyan
  { hex: '#d29922', minimapFill: 'rgba(210, 153, 34, 0.72)', minimapStroke: '#d29922' },  // 3: Muted Amber
  { hex: '#8250df', minimapFill: 'rgba(130, 80, 223, 0.68)', minimapStroke: '#8250df' },  // 4: Muted Violet
  { hex: '#cf222e', minimapFill: 'rgba(207, 34, 46, 0.68)', minimapStroke: '#cf222e' },   // 5: Muted Rose
];

// 动态分支色彩注册表 (SSOT Dynamic Branch Color Registry)
const branchIndexMap = new Map<string, number>();

function ensureBranchIndex(branchName: string): number {
  if (branchName === 'main' || branchName === 'master') {
    branchIndexMap.set(branchName, 0);
    return 0;
  }
  const existing = branchIndexMap.get(branchName);
  if (existing !== undefined) return existing;
  const activeNonMainCount = Array.from(branchIndexMap.keys()).filter(
    (k) => k !== 'main' && k !== 'master'
  ).length;
  const colorIdx = 1 + (activeNonMainCount % (BRANCH_PALETTE.length - 1));
  branchIndexMap.set(branchName, colorIdx);
  return colorIdx;
}

export function registerBranches(branches: string[]): void {
  branches.forEach((b) => {
    if (b) ensureBranchIndex(b);
  });
}

export function resetBranchColorRegistry(): void {
  branchIndexMap.clear();
  branchIndexMap.set('main', 0);
  branchIndexMap.set('master', 0);
}

export function getBranchColorDef(branchName?: string): BranchColorDef {
  if (!branchName || branchName === 'main' || branchName === 'master') {
    return BRANCH_PALETTE[0];
  }
  const index = ensureBranchIndex(branchName);
  return BRANCH_PALETTE[index % BRANCH_PALETTE.length];
}

export function getBranchBadgeClass(_branchName?: string): string {
  return 'border-line bg-surface text-ink-secondary';
}

export function getBranchHexColor(branchName?: string): string {
  return getBranchColorDef(branchName).hex;
}

export function getMiniMapNodeFill(branchName?: string, isSelected?: boolean, isActive?: boolean): string {
  if (isSelected) return 'var(--accent)';
  if (isActive) return 'var(--good-fg)';
  return getBranchColorDef(branchName).minimapFill;
}

export function getMiniMapNodeStroke(branchName?: string, isSelected?: boolean, isActive?: boolean): string {
  if (isSelected) return 'var(--text-primary)';
  if (isActive) return 'var(--good-fg)';
  return getBranchColorDef(branchName).minimapStroke;
}
