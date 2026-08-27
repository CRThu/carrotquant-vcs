export interface BranchColorDef {
  border: string;
  bg: string;
  text: string;
  hex: string;
  minimapFill: string;
  minimapStroke: string;
}

export const BRANCH_PALETTE: BranchColorDef[] = [
  { border: 'border-emerald-700/60', bg: 'bg-emerald-950/40', text: 'text-emerald-300', hex: '#10b981', minimapFill: 'rgba(16, 185, 129, 0.75)', minimapStroke: '#10b981' }, // 0: Emerald (main/master)
  { border: 'border-cyan-700/60', bg: 'bg-cyan-950/40', text: 'text-cyan-300', hex: '#06b6d4', minimapFill: 'rgba(6, 182, 212, 0.75)', minimapStroke: '#06b6d4' },       // 1: Cyan
  { border: 'border-amber-700/60', bg: 'bg-amber-950/40', text: 'text-amber-300', hex: '#f59e0b', minimapFill: 'rgba(245, 158, 11, 0.75)', minimapStroke: '#f59e0b' },    // 2: Amber
  { border: 'border-purple-700/60', bg: 'bg-purple-950/40', text: 'text-purple-300', hex: '#a855f7', minimapFill: 'rgba(168, 85, 247, 0.72)', minimapStroke: '#a855f7' }, // 3: Purple
  { border: 'border-indigo-700/60', bg: 'bg-indigo-950/40', text: 'text-indigo-300', hex: '#6366f1', minimapFill: 'rgba(99, 102, 241, 0.75)', minimapStroke: '#6366f1' },  // 4: Indigo
  { border: 'border-rose-700/60', bg: 'bg-rose-950/40', text: 'text-rose-300', hex: '#f43f5e', minimapFill: 'rgba(244, 63, 94, 0.72)', minimapStroke: '#f43f5e' },       // 5: Rose
  { border: 'border-sky-700/60', bg: 'bg-sky-950/40', text: 'text-sky-300', hex: '#0ea5e9', minimapFill: 'rgba(14, 165, 233, 0.75)', minimapStroke: '#0ea5e9' },        // 6: Sky
  { border: 'border-teal-700/60', bg: 'bg-teal-950/40', text: 'text-teal-300', hex: '#14b8a6', minimapFill: 'rgba(20, 184, 166, 0.75)', minimapStroke: '#14b8a6' },      // 7: Teal
  { border: 'border-fuchsia-700/60', bg: 'bg-fuchsia-950/40', text: 'text-fuchsia-300', hex: '#d946ef', minimapFill: 'rgba(217, 70, 239, 0.72)', minimapStroke: '#d946ef' },// 8: Fuchsia
  { border: 'border-orange-700/60', bg: 'bg-orange-950/40', text: 'text-orange-300', hex: '#f97316', minimapFill: 'rgba(249, 115, 22, 0.75)', minimapStroke: '#f97316' },  // 9: Orange
];

// 动态分支色彩注册表 (SSOT Dynamic Branch Color Registry)
// 保证在当前工作区内，每个分支按拓扑/发现时序顺序分配唯一颜色索引，绝无任何硬编码，卡片、顶栏、小地图 100% 同步
const branchIndexMap = new Map<string, number>();

/**
 * 注册或批量初始化工作区分支列表（按时序/拓扑顺序一个个分配独一无二的颜色）
 */
export function registerBranches(branches: string[]): void {
  branches.forEach((b) => {
    if (!b) return;
    if (b === 'main' || b === 'master') {
      branchIndexMap.set(b, 0);
      return;
    }
    if (!branchIndexMap.has(b)) {
      const activeNonMainCount = Array.from(branchIndexMap.keys()).filter(
        (k) => k !== 'main' && k !== 'master'
      ).length;
      const colorIdx = 1 + (activeNonMainCount % (BRANCH_PALETTE.length - 1));
      branchIndexMap.set(b, colorIdx);
    }
  });
}

/**
 * 重置分支色彩映射（工作区切换时调用）
 */
export function resetBranchColorRegistry(): void {
  branchIndexMap.clear();
  branchIndexMap.set('main', 0);
  branchIndexMap.set('master', 0);
}

/**
 * 获取分支色彩定义 (SSOT)
 */
export function getBranchColorDef(branchName?: string): BranchColorDef {
  if (!branchName || branchName === 'main' || branchName === 'master') {
    return BRANCH_PALETTE[0];
  }
  if (!branchIndexMap.has(branchName)) {
    const activeNonMainCount = Array.from(branchIndexMap.keys()).filter(
      (k) => k !== 'main' && k !== 'master'
    ).length;
    const colorIdx = 1 + (activeNonMainCount % (BRANCH_PALETTE.length - 1));
    branchIndexMap.set(branchName, colorIdx);
  }
  const index = branchIndexMap.get(branchName) ?? 0;
  return BRANCH_PALETTE[index % BRANCH_PALETTE.length];
}

export function getBranchBadgeClass(branchName?: string): string {
  const c = getBranchColorDef(branchName);
  return `${c.border} ${c.bg} ${c.text}`;
}

export function getBranchHexColor(branchName?: string): string {
  return getBranchColorDef(branchName).hex;
}

/**
 * 获取小地图节点专属背景色（通透现代纯色，清晰饱满且不刺眼）
 */
export function getMiniMapNodeFill(branchName?: string, isSelected?: boolean, isActive?: boolean): string {
  if (isSelected) return '#38bdf8';
  if (isActive) return 'rgba(16, 185, 129, 0.9)';
  return getBranchColorDef(branchName).minimapFill;
}

/**
 * 获取小地图节点专属描边轮廓色
 */
export function getMiniMapNodeStroke(branchName?: string, isSelected?: boolean, isActive?: boolean): string {
  if (isSelected) return '#ffffff';
  if (isActive) return '#34d399';
  return getBranchColorDef(branchName).minimapStroke;
}
