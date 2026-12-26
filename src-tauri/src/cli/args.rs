use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;

#[derive(Parser, Debug, Clone)]
#[command(
    name = "cqvcs",
    about = "CarrotQuant VCS - 物理平铺式量化策略版本控制系统",
    version = env!("CARGO_PKG_VERSION"),
    propagate_version = true
)]
pub struct Cli {
    #[arg(short = 'C', long, global = true, help = "指定策略工作区根目录路径 (默认自动逐级向上追溯)")]
    pub workspace: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Subcommand, Debug, Clone, PartialEq)]
pub enum Commands {
    /// 启动独立 Axum REST API 后端服务
    Server {
        #[arg(short, long, value_name = "IP:PORT", help = "监听地址与端口 (默认 127.0.0.1:28888，如 0.0.0.0:28888)")]
        bind: Option<SocketAddr>,

        #[arg(long, help = "API 鉴权 Token (也可通过 CQVCS_API_TOKEN 环境变量配置；未配置时须显式传 --insecure)")]
        token: Option<String>,

        #[arg(long, help = "显式允许无 Token 启动（仅限可信环境）")]
        insecure: bool,
    },

    /// 初始化新的策略工作区
    Init {
        #[arg(help = "目标目录路径 (默认当前目录)")]
        path: Option<PathBuf>,

        #[arg(short, long, help = "工作区名称 (默认采用目标文件夹名称)")]
        name: Option<String>,

        #[arg(long, value_name = "PATH", help = "指标文件路径 (如 report/report.json；不传则默认不读取指标)")]
        metric_source: Option<String>,
    },

    /// 查看当前工作区状态、HEAD版本与分支概况
    Status,

    /// 查看或修改当前工作区配置 (省略 -n 时输出当前配置)
    Config {
        #[arg(short = 'n', long, help = "新的工作区名称")]
        name: Option<String>,
    },

    /// 输出指定引用或当前版本的纯绝对路径（无标签、无色码，供脚本直接使用）
    Path {
        #[arg(value_name = "REF", help = "引用 (HEAD / v1 / 目录名 / 标签 / 分支)，省略时默认为 HEAD")]
        target_version: Option<String>,
    },

    /// 查看指定版本或当前版本的详细信息与回测指标
    Show {
        #[arg(value_name = "REF", help = "引用 (HEAD / v1 / 目录名 / 标签 / 分支)，省略时默认为 HEAD")]
        target_version: Option<String>,
    },

    /// 从父版本原子克隆派生新目录并推进分支指针（默认父版本为 HEAD；空工作区请改用 new）
    Fork {
        #[arg(
            short = 's',
            long,
            required_unless_present = "summary_file",
            conflicts_with = "summary_file",
            help = "版本说明 (写入索引 summary；未指定 -t 时取首条非空行作为 title)"
        )]
        summary: Option<String>,

        #[arg(
            short = 'F',
            long,
            value_name = "PATH",
            conflicts_with = "summary",
            help = "从文件读取版本说明 (传 '-' 从 stdin 读取)"
        )]
        summary_file: Option<PathBuf>,

        #[arg(short = 'd', long, help = "物理目录名 (可选，默认生成无数字随机英文名；禁 HEAD 与 v{N})")]
        dir: Option<String>,

        #[arg(short = 't', long, help = "版本标题 (可选)")]
        title: Option<String>,

        #[arg(long, help = "指定父版本引用 (默认从当前活跃版本 HEAD 克隆)")]
        from: Option<String>,

        #[arg(short = 'b', long, help = "指定所属分支 (默认当前活跃分支；支持中文与层级 '/')")]
        branch: Option<String>,

        #[arg(long, help = "乐观并发校验：要求当前 HEAD 匹配指定引用")]
        expect_head: Option<String>,
    },

    /// 创建空目录版本（不克隆文件；默认继承 HEAD 血统，空工作区或 --root 时为根节点）
    New {
        #[arg(
            short = 's',
            long,
            required_unless_present = "summary_file",
            conflicts_with = "summary_file",
            help = "版本说明 (写入索引 summary；未指定 -t 时取首条非空行作为 title)"
        )]
        summary: Option<String>,

        #[arg(
            short = 'F',
            long,
            value_name = "PATH",
            conflicts_with = "summary",
            help = "从文件读取版本说明 (传 '-' 从 stdin 读取)"
        )]
        summary_file: Option<PathBuf>,

        #[arg(short = 'd', long, help = "物理目录名 (可选，默认生成无数字随机英文名；禁 HEAD 与 v{N})")]
        dir: Option<String>,

        #[arg(short = 't', long, help = "版本标题 (可选)")]
        title: Option<String>,

        #[arg(long, conflicts_with = "root", help = "指定父版本引用 (仅挂血统，不克隆文件)")]
        from: Option<String>,

        #[arg(long, conflicts_with = "from", help = "创建无父节点根节点 (parents: [])；非空分支须配 -b")]
        root: bool,

        #[arg(short = 'b', long, help = "指定所属分支 (默认当前活跃分支；支持中文与层级 '/')")]
        branch: Option<String>,

        #[arg(long, help = "乐观并发校验：要求当前 HEAD 匹配指定引用")]
        expect_head: Option<String>,
    },

    /// 修改版本元数据、所属分支、父血统或原子重命名物理目录（不修改文件内容；-s 仅更新 summary，不自动改 title）
    Meta {
        #[arg(value_name = "REF", help = "目标版本引用 (HEAD / v1 / 目录名 / 标签 / 分支)")]
        target: String,

        #[arg(short = 'd', long, help = "新的物理目录名 (禁 HEAD 与 v{N})")]
        dir: Option<String>,

        #[arg(short = 'b', long, help = "新的所属分支 (不存在则自动创建，按拓扑叶节点联动分支头指针)")]
        branch: Option<String>,

        #[arg(
            long,
            value_delimiter = ',',
            value_name = "REF,...",
            conflicts_with = "root",
            help = "新的父版本引用列表 (逗号分隔，保序去重；禁自引用与成环，不动文件与分支指针)"
        )]
        parents: Option<Vec<String>>,

        #[arg(long, conflicts_with = "parents", help = "设为无父节点根节点 (parents: [])")]
        root: bool,

        #[arg(short = 't', long, help = "新的版本标题")]
        title: Option<String>,

        #[arg(short = 's', long, conflicts_with = "summary_file", help = "新的说明 summary (不自动改动 title)")]
        summary: Option<String>,

        #[arg(
            short = 'F',
            long,
            value_name = "PATH",
            conflicts_with = "summary",
            help = "从文件读取说明 summary (传 '-' 从 stdin 读取)"
        )]
        summary_file: Option<PathBuf>,
    },

    /// 安全删除版本至回收站 (.trash/) 并自动桥接下游血统
    Delete {
        #[arg(value_name = "REF", help = "目标版本引用 (HEAD / v1 / 目录名 / 标签 / 分支)")]
        target: String,

        #[arg(long, value_name = "REF", help = "删除分支头后若存在多个并行叶节点，显式指定新分支头指针")]
        head: Option<String>,
    },

    /// 管理回收站 (.trash/)
    Trash {
        #[command(subcommand)]
        action: Option<TrashCommands>,
    },

    /// 切换活跃分支或版本指针（不动磁盘文件，仅更新 cqvcs.yaml 指针）
    Switch {
        #[arg(help = "目标引用 (无 -b 时按 HEAD/v{N}/目录名/标签 解析，不匹配分支；配 -b 时作为新建分支起点)")]
        target: Option<String>,

        #[arg(short = 'b', long = "branch", help = "切换至目标分支 (存在则切换，不存在则新建并切换；与 fork/new/merge/meta -b 语义统一)")]
        create_branch: Option<String>,
    },

    /// 分支管理 (列出、创建、删除空分支、重命名)
    Branch {
        #[arg(conflicts_with_all = ["delete", "rename"], help = "新分支名称 (省略时列出所有分支)")]
        name: Option<String>,

        #[arg(
            value_name = "START_REF",
            requires = "name",
            conflicts_with_all = ["delete", "rename"],
            help = "新分支起点引用 (可选，默认当前活跃版本)"
        )]
        start_ref: Option<String>,

        #[arg(short = 'd', long, conflicts_with_all = ["name", "rename"], help = "删除指定空分支 (分支仍含版本时报错)")]
        delete: Option<String>,

        #[arg(
            short = 'r',
            long,
            num_args = 2,
            value_names = ["OLD", "NEW"],
            conflicts_with_all = ["name", "delete"],
            help = "重命名分支"
        )]
        rename: Option<Vec<String>>,
    },

    /// 克隆 --base 目录并记录多父血统（不做自动文本合并，须按 diff 手动整合）
    Merge {
        #[arg(help = "要合并的目标分支或版本引用", required = true)]
        target: String,

        #[arg(
            short = 's',
            long,
            required_unless_present = "summary_file",
            conflicts_with = "summary_file",
            help = "合并说明 (写入索引 summary；未指定 -t 时取首条非空行作为 title)"
        )]
        summary: Option<String>,

        #[arg(
            short = 'F',
            long,
            value_name = "PATH",
            conflicts_with = "summary",
            help = "从文件读取合并说明 (传 '-' 从 stdin 读取)"
        )]
        summary_file: Option<PathBuf>,

        #[arg(short = 'd', long, help = "合并后新物理目录名 (可选，默认生成无数字随机英文名；禁 HEAD 与 v{N})")]
        dir: Option<String>,

        #[arg(short = 't', long, help = "合并版本标题 (可选)")]
        title: Option<String>,

        #[arg(long, help = "指定作为目录底本克隆的父版本引用 (默认当前活跃版本 HEAD)")]
        base: Option<String>,

        #[arg(short = 'b', long, help = "指定合并所属分支 (默认当前活跃分支)")]
        branch: Option<String>,

        #[arg(long, help = "乐观并发校验：要求当前 HEAD 匹配指定引用")]
        expect_head: Option<String>,
    },

    /// 比对两个版本或指定文件的差异
    Diff {
        #[arg(help = "基准版本引用 (如 v1, main, HEAD)")]
        base: String,

        #[arg(help = "目标版本引用 (如 v2, production)")]
        target: String,

        #[arg(short = 'p', long, conflicts_with_all = ["stat", "name_only"], help = "比对指定相对文件路径")]
        path: Option<String>,

        #[arg(long, conflicts_with_all = ["path", "name_only"], help = "仅输出文件增删改统计摘要")]
        stat: bool,

        #[arg(short = 'a', long, conflicts_with = "path", help = "同时包含未变化的 (unchanged) 文件")]
        all: bool,

        #[arg(long, conflicts_with_all = ["path", "stat"], help = "仅输出变动文件路径列表")]
        name_only: bool,

        #[arg(short = 'U', long, default_value_t = 3, help = "统一 Diff 上下文行数")]
        unified: usize,
    },

    /// 查看策略演进拓扑历史
    Log {
        #[arg(short = 'n', long, help = "限制输出的最大记录条数")]
        limit: Option<usize>,

        #[arg(short = 'b', long, help = "仅显示指定分支的版本")]
        branch: Option<String>,

        #[arg(long, help = "单行紧凑模式")]
        oneline: bool,
    },

    /// 业务标签管理 (列出、创建、删除)
    Tag {
        #[arg(conflicts_with = "delete", help = "标签名称 (省略时列出所有标签)")]
        name: Option<String>,

        #[arg(value_name = "REF", requires = "name", conflicts_with = "delete", help = "目标版本引用 (默认为 HEAD)")]
        target_version: Option<String>,

        #[arg(short = 'd', long, conflicts_with_all = ["name", "target_version", "force"], help = "删除指定标签")]
        delete: Option<String>,

        #[arg(short = 'f', long, conflicts_with = "delete", help = "强制覆盖已存在的同名标签")]
        force: bool,
    },

    /// 锁定版本（写入 .lock 逻辑软锁，拦截 VCS 修改/删除/改名；不改 OS 权限）
    Lock {
        #[arg(value_name = "REF", help = "目标版本引用 (默认 HEAD)")]
        target_version: Option<String>,
    },

    /// 解除版本锁定（移除 .lock 软锁文件）
    Unlock {
        #[arg(value_name = "REF", help = "目标版本引用 (默认 HEAD)")]
        target_version: Option<String>,
    },

    /// 配置或查看工作区指标展示规则 (省略子命令时查看当前配置)
    Metric {
        #[command(subcommand)]
        action: Option<MetricCommands>,
    },

    /// 扫描物理磁盘目录自愈拓扑与流水号
    Reindex,

    /// 只读工作区健康体检 (检测悬空目录、重复目录名、孤儿锁、无效忽略规则等)
    Doctor,
}

#[derive(Subcommand, Debug, Clone, PartialEq)]
pub enum MetricCommands {
    /// 设置指标来源文件，或使用 --clear 清空整个指标配置回 null
    Source {
        #[arg(
            value_name = "PATH",
            required_unless_present = "clear",
            conflicts_with = "clear",
            help = "版本目录内的 JSON/YAML 指标相对路径"
        )]
        path: Option<String>,

        #[arg(long, conflicts_with = "path", help = "清空整个 metric_display 配置回 null")]
        clear: bool,
    },
    /// 设置用于匹配 -p/--profile 分组的指标键路径 (dot.path)，或使用 --clear 清空
    Match {
        #[arg(
            value_name = "DOT_PATH",
            required_unless_present = "clear",
            conflicts_with = "clear",
            help = "指标对象内的点分路径，用于匹配 -p/--profile 分组 (如 meta.kind)"
        )]
        path: Option<String>,

        #[arg(long, conflicts_with = "path", help = "清空 match_key")]
        clear: bool,
    },
    /// 添加或按 key 覆盖指标展示字段 (无 -p 改默认 fields，有 -p 改对应 profile)
    Add {
        #[arg(help = "指标键名或点分路径 (如 summary.sharpe)")]
        key: String,

        #[arg(help = "展示标签 (如 Sharpe)")]
        label: String,

        #[arg(short = 'p', long, help = "目标分组名 (配合 metric match 使用)")]
        profile: Option<String>,
    },
    /// 删除指标展示字段 (profile 删空自动移除该组)
    Remove {
        #[arg(help = "要删除的指标键名")]
        key: String,

        #[arg(short = 'p', long, help = "目标分组名 (省略时删除默认 fields 中的字段)")]
        profile: Option<String>,
    },
    /// 横向对比多个版本的回测指标 (已配字段时默认按规则展示；--all 全量展开)
    Compare {
        #[arg(value_name = "REF", help = "要对比的版本引用列表 (省略时对比全部版本)")]
        versions: Vec<String>,

        #[arg(short = 'a', long, help = "忽略字段筛选，全量扁平化展开所有指标键")]
        all: bool,
    },
}

#[derive(Subcommand, Debug, Clone, PartialEq)]
pub enum TrashCommands {
    /// 列出回收站中的所有已删除版本
    List,
    /// 从回收站还原指定逻辑版本 ID
    Restore {
        #[arg(help = "要还原的逻辑版本 ID (如 v2)")]
        version_id: String,
    },
    /// 彻底清空回收站
    Purge {
        #[arg(short = 'y', long, help = "确认永久清空回收站")]
        yes: bool,
    },
}
