use std::collections::HashMap;
use std::fs;
use tempfile::tempdir;

use carrotquant_vcs_lib::core::dag_engine::DagEngine;
use carrotquant_vcs_lib::core::diff_engine::DiffEngine;
use carrotquant_vcs_lib::core::file_ops::{self, DEFAULT_IGNORES};
use carrotquant_vcs_lib::core::index_manager::IndexManager;
use carrotquant_vcs_lib::core::lock_manager;
use carrotquant_vcs_lib::core::trash_manager::TrashManager;
use carrotquant_vcs_lib::core::backup_engine::BackupEngine;
use carrotquant_vcs_lib::core::workspace::WorkspaceManager;
use carrotquant_vcs_lib::models::{FileChangeStatus, VersionMeta, WorkspaceIndex};

// ==================== 1. DAG 引擎与版本拓扑测试 ====================

#[test]
fn test_dag_topological_sort_and_edges() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();

    let mut index = index_mgr.init_index(root, "Test-CTA").unwrap();

    // 构造单链与菱形 Merge: v1 -> v2 -> v4, v1 -> v3 -> v4
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            name: "sma_base".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "基础版本".to_string(),
            created_at: "2026-08-20 10:00:00".to_string(),
            summary: "初始双均线".to_string(),
        },
    );
    index.versions.insert(
        "v2".to_string(),
        VersionMeta {
            name: "rsi_filter".to_string(),
            parents: vec!["v1".to_string()],
            branch: "feature/rsi".to_string(),
            title: "RSI 过滤".to_string(),
            created_at: "2026-08-21 10:00:00".to_string(),
            summary: "RSI 震荡".to_string(),
        },
    );
    index.versions.insert(
        "v3".to_string(),
        VersionMeta {
            name: "atr_stop".to_string(),
            parents: vec!["v1".to_string()],
            branch: "feature/atr".to_string(),
            title: "ATR 止损".to_string(),
            created_at: "2026-08-22 10:00:00".to_string(),
            summary: "ATR 动态止损".to_string(),
        },
    );
    index.versions.insert(
        "v4".to_string(),
        VersionMeta {
            name: "combo_merge".to_string(),
            parents: vec!["v2".to_string(), "v3".to_string()],
            branch: "main".to_string(),
            title: "双特性合并".to_string(),
            created_at: "2026-08-23 10:00:00".to_string(),
            summary: "融合策略".to_string(),
        },
    );

    // 创建对应物理目录
    for (dir_name, _title) in [
        ("sma_base", "sma_base"),
        ("rsi_filter", "rsi_filter"),
        ("atr_stop", "atr_stop"),
        ("combo_merge", "combo_merge"),
    ] {
        let v_dir = root.join(dir_name);
        file_ops::create_empty_version_dir(&v_dir).unwrap();
    }

    let graph = DagEngine::build_dag_graph(root, &index_mgr, &index).unwrap();
    assert_eq!(graph.nodes.len(), 4);
    assert_eq!(graph.edges.len(), 4);

    let v4_node = graph.nodes.iter().find(|n| n.id == "v4").unwrap();
    let v1_node = graph.nodes.iter().find(|n| n.id == "v1").unwrap();
    assert!(v4_node.position.x > v1_node.position.x);
}

#[test]
fn test_dag_cycle_detection() {
    let mut versions = HashMap::new();
    // 人为构造循环依赖: A -> B -> C -> A
    versions.insert(
        "v1".to_string(),
        VersionMeta {
            name: "a".to_string(),
            parents: vec!["v3".to_string()],
            branch: "main".to_string(),
            title: "A".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    versions.insert(
        "v2".to_string(),
        VersionMeta {
            name: "b".to_string(),
            parents: vec!["v1".to_string()],
            branch: "main".to_string(),
            title: "B".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );
    versions.insert(
        "v3".to_string(),
        VersionMeta {
            name: "c".to_string(),
            parents: vec!["v2".to_string()],
            branch: "main".to_string(),
            title: "C".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );

    let res = DagEngine::detect_cycle(&versions);
    assert!(res.is_err());
    let err_str = res.unwrap_err().to_string();
    assert!(err_str.contains("环路依赖"));
}

#[test]
fn test_dag_auto_pruning_and_parent_adoption() {
    let mut index = WorkspaceIndex {
        workspace_name: "Test".to_string(),
        active_version: Some("v3".to_string()),
        active_branch: "feature/rsi".to_string(),
        next_version_id: 4,
        metric_display: None,
        branches: [("main".to_string(), "v1".to_string()), ("feature/rsi".to_string(), "v3".to_string())].into(),
        tags: [("prod".to_string(), "v3".to_string())].into(),
        versions: [
            (
                "v1".to_string(),
                VersionMeta {
                    name: "base".to_string(),
                    parents: vec![],
                    branch: "main".to_string(),
                    title: "Base".to_string(),
                    created_at: "".to_string(),
                    summary: "".to_string(),
                },
            ),
            (
                "v2".to_string(),
                VersionMeta {
                    name: "draft".to_string(),
                    parents: vec!["v1".to_string()],
                    branch: "feature/rsi".to_string(),
                    title: "Draft".to_string(),
                    created_at: "".to_string(),
                    summary: "".to_string(),
                },
            ),
            (
                "v3".to_string(),
                VersionMeta {
                    name: "fine".to_string(),
                    parents: vec!["v2".to_string()],
                    branch: "feature/rsi".to_string(),
                    title: "Fine".to_string(),
                    created_at: "".to_string(),
                    summary: "".to_string(),
                },
            ),
        ].into(),
    };

    // 1. 删除中间节点 v2 -> 验证 v3 自动继承祖父节点 v1 (桥接连线)
    DagEngine::prune_version(&mut index, "v2");
    assert!(!index.versions.contains_key("v2"));
    assert_eq!(index.versions.get("v3").unwrap().parents, vec!["v1".to_string()]);
    assert_eq!(index.branches.get("feature/rsi"), Some(&"v3".to_string()));

    // 2. 删除当前激活版本兼分支 Head 节点 v3 -> 验证 active_version 自动回拨至 v1，feature/rsi 分支安全移除，标签 prod 被清洗
    DagEngine::prune_version(&mut index, "v3");
    assert!(!index.versions.contains_key("v3"));
    assert_eq!(index.active_version, Some("v1".to_string()));
    assert!(!index.branches.contains_key("feature/rsi"));
    assert!(!index.tags.contains_key("prod"));

    // 3. 验证即使删除了 v3，后续流水号依然单调递增分配为 4 (绝不回退复用历史/已删除版本号)
    let tmp = tempdir().unwrap();
    let index_mgr = IndexManager::new();
    let next_id = index_mgr.allocate_next_version_id(tmp.path(), &mut index);
    assert_eq!(next_id, 4);
    assert_eq!(index.next_version_id, 5);

    // 4. 删除根节点 v1 -> 验证全库清空后 active_version 为 None
    DagEngine::prune_version(&mut index, "v1");
    assert!(!index.versions.contains_key("v1"));
    assert_eq!(index.active_version, None);
}

#[test]
fn test_sequence_id_allocation() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "Test").unwrap();

    // 初始应分配 1
    let id1 = index_mgr.allocate_next_version_id(root, &mut index);
    assert_eq!(id1, 1);

    // 手动创建外部目录 v5_custom_test
    fs::create_dir_all(root.join("v5_custom_test")).unwrap();

    // 再次分配应自动跳至 6
    let id2 = index_mgr.allocate_next_version_id(root, &mut index);
    assert_eq!(id2, 6);
}

#[test]
fn test_path_traversal_defense() {
    assert!(file_ops::sanitize_relative_path("../../etc/passwd").is_err());
    assert!(file_ops::sanitize_relative_path("..\\..\\Windows\\System32").is_err());
    assert!(file_ops::sanitize_relative_path("/root/secret").is_err());

    let clean = file_ops::sanitize_relative_path("src/strategy.py").unwrap();
    assert_eq!(clean.to_string_lossy().replace('\\', "/"), "src/strategy.py");
}

// ==================== 2. YAML 与多行中文 Unicode 测试 ====================

#[test]
fn test_yaml_multiline_chinese_unicode() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "CTA策略研究库 🚀").unwrap();

    let rich_summary = "本策略为高频 Alpha 因子挖掘策略：\n- 支持 500+ 量化特征\n- 数学公式：$\\alpha = \\text{Rank}(\\Delta P)$\n- 生产环境已实盘验证。";
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            name: "alpha".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "多因子融合基准 🌟".to_string(),
            created_at: "2026-08-26 14:00:00".to_string(),
            summary: rich_summary.to_string(),
        },
    );

    index_mgr.write_index(root, &index).unwrap();

    let read_back = index_mgr.read_index(root).unwrap();
    assert_eq!(read_back.workspace_name, "CTA策略研究库 🚀");
    let ver = read_back.versions.get("v1").unwrap();
    assert_eq!(ver.title, "多因子融合基准 🌟");
    assert_eq!(ver.summary, rich_summary);
}

#[test]
fn test_yaml_natural_numerical_sort_serialization() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "Ordered-WS").unwrap();

    // 乱序插入 versions: v10, v2, v1, v11, v3
    for (id, name) in [
        ("v10", "strat_10"),
        ("v2", "strat_2"),
        ("v1", "strat_1"),
        ("v11", "strat_11"),
        ("v3", "strat_3"),
    ] {
        index.versions.insert(
            id.to_string(),
            VersionMeta {
                name: name.to_string(),
                parents: vec![],
                branch: "main".to_string(),
                title: format!("Title {}", id),
                created_at: "".to_string(),
                summary: "".to_string(),
            },
        );
    }

    // 按创建先后顺序插入 branches: main -> feature/rsi -> feature/combo
    index.branches.clear();
    index.branches.insert("main".to_string(), "v1".to_string());
    index.branches.insert("feature/rsi".to_string(), "v2".to_string());
    index.branches.insert("feature/combo".to_string(), "v11".to_string());

    // 后续推进 main 分支指针至 v6 (值改变，插入顺序绝不改变)
    index.branches.insert("main".to_string(), "v6".to_string());

    // 按打标先后顺序插入 tags: candidate -> production_ready -> backtest_best
    index.tags.clear();
    index.tags.insert("candidate".to_string(), "v4".to_string());
    index.tags.insert("production_ready".to_string(), "v5".to_string());
    index.tags.insert("backtest_best".to_string(), "v8".to_string());

    index_mgr.write_index(root, &index).unwrap();

    // 读取生成的 YAML 原始内容进行文本顺序断言
    let raw_yaml = fs::read_to_string(root.join("index.yaml")).unwrap();

    // 1. versions 应严格按 v1 -> v2 -> v3 -> v10 -> v11 顺序排列
    let pos_v1 = raw_yaml.find("  v1:").unwrap();
    let pos_v2 = raw_yaml.find("  v2:").unwrap();
    let pos_v3 = raw_yaml.find("  v3:").unwrap();
    let pos_v10 = raw_yaml.find("  v10:").unwrap();
    let pos_v11 = raw_yaml.find("  v11:").unwrap();

    assert!(pos_v1 < pos_v2);
    assert!(pos_v2 < pos_v3);
    assert!(pos_v3 < pos_v10);
    assert!(pos_v10 < pos_v11);

    // 2. branches 应按分支创建先后顺序 (main -> feature/rsi -> feature/combo) 排列
    let pos_b_main = raw_yaml.find("  main: v6").unwrap();
    let pos_b_rsi = raw_yaml.find("  feature/rsi: v2").unwrap();
    let pos_b_combo = raw_yaml.find("  feature/combo: v11").unwrap();

    assert!(pos_b_main < pos_b_rsi);
    assert!(pos_b_rsi < pos_b_combo);

    // 3. tags 应按打标先后顺序 (candidate -> production_ready -> backtest_best) 排列
    let pos_t_cand = raw_yaml.find("  candidate: v4").unwrap();
    let pos_t_prod = raw_yaml.find("  production_ready: v5").unwrap();
    let pos_t_best = raw_yaml.find("  backtest_best: v8").unwrap();

    assert!(pos_t_cand < pos_t_prod);
    assert!(pos_t_prod < pos_t_best);
}

// ==================== 3. 物理锁定与 SSOT 测试 ====================

#[test]
fn test_physical_lock_manager() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let strat_dir = root.join("test_strategy");
    fs::create_dir_all(&strat_dir).unwrap();

    // 1. 初始未锁定
    assert!(!lock_manager::is_locked(&strat_dir));

    // 2. 加锁 -> 生成 .lock 文件
    lock_manager::lock_version(&strat_dir).unwrap();
    assert!(lock_manager::is_locked(&strat_dir));
    assert!(strat_dir.join(".lock").is_file());

    // 3. 解锁 -> 删除 .lock 文件
    lock_manager::unlock_version(&strat_dir).unwrap();
    assert!(!lock_manager::is_locked(&strat_dir));
    assert!(!strat_dir.join(".lock").exists());

    // 4. 批量清除所有锁
    for i in 1..=5 {
        let d = root.join(format!("strategy_{}", i));
        fs::create_dir_all(&d).unwrap();
        lock_manager::lock_version(&d).unwrap();
    }
    let cleared = lock_manager::clear_all_locks(root).unwrap();
    assert_eq!(cleared, 5);
}

// ==================== 4. Diff 引擎与状态矩阵测试 ====================

#[test]
fn test_diff_engine_matrix_and_binary() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    let v1_dir = root.join("base_strat");
    let v2_dir = root.join("mod_strat");

    fs::create_dir_all(v1_dir.join("src")).unwrap();
    fs::create_dir_all(v2_dir.join("src")).unwrap();
    fs::create_dir_all(v1_dir.join("artifacts")).unwrap();
    fs::create_dir_all(v2_dir.join("artifacts")).unwrap();

    // Unchanged
    fs::write(v1_dir.join("src/common.py"), "print('hello')").unwrap();
    fs::write(v2_dir.join("src/common.py"), "print('hello')").unwrap();

    // Modified
    fs::write(v1_dir.join("src/strategy.py"), "version = 1").unwrap();
    fs::write(v2_dir.join("src/strategy.py"), "version = 2\nnew_line = True").unwrap();

    // Deleted in v2
    fs::write(v1_dir.join("src/old_factor.py"), "def old(): pass").unwrap();

    // Added in v2
    fs::write(v2_dir.join("src/new_factor.py"), "def new(): pass").unwrap();

    // Binary file (.png with null bytes)
    fs::write(v2_dir.join("artifacts/curve.png"), vec![0x89, 0x50, 0x4E, 0x47, 0x00, 0x00]).unwrap();

    let diff_res = DiffEngine::compute_diff(root, "base_strat", "mod_strat", Some("src/strategy.py")).unwrap();

    assert_eq!(diff_res.changed_files.len(), 5);

    let mod_file = diff_res.changed_files.iter().find(|f| f.path == "src/strategy.py").unwrap();
    assert_eq!(mod_file.status, FileChangeStatus::Modified);

    let del_file = diff_res.changed_files.iter().find(|f| f.path == "src/old_factor.py").unwrap();
    assert_eq!(del_file.status, FileChangeStatus::Deleted);

    let add_file = diff_res.changed_files.iter().find(|f| f.path == "src/new_factor.py").unwrap();
    assert_eq!(add_file.status, FileChangeStatus::Added);

    let unch_file = diff_res.changed_files.iter().find(|f| f.path == "src/common.py").unwrap();
    assert_eq!(unch_file.status, FileChangeStatus::Unchanged);

    let bin_file = diff_res.changed_files.iter().find(|f| f.path == "artifacts/curve.png").unwrap();
    assert!(bin_file.is_binary);

    // 检验 Monaco diff 内容
    let detail = diff_res.file_diff.unwrap();
    assert_eq!(detail.path, "src/strategy.py");
    assert_eq!(detail.language, "python");
    assert_eq!(detail.base_content, "version = 1");
    assert!(detail.target_content.contains("new_line = True"));
}

// ==================== 5. .vcsignore 与克隆过滤测试 ====================

#[test]
fn test_vcsignore_and_clone_filtering() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    let src = root.join("src_strat");
    let dst = root.join("dst_strat");

    fs::create_dir_all(src.join("src/__pycache__")).unwrap();
    fs::create_dir_all(src.join("docs")).unwrap();

    fs::write(src.join("src/main.py"), "main").unwrap();
    fs::write(src.join("src/__pycache__/main.cpython-310.pyc"), "bytecode").unwrap();
    fs::write(src.join("src/temp.tmp"), "temp").unwrap();
    fs::write(src.join(".lock"), "").unwrap();

    let ignore_rules: Vec<String> = DEFAULT_IGNORES.iter().map(|s| s.to_string()).collect();
    file_ops::clone_version_dir(&src, &dst, &ignore_rules).unwrap();

    assert!(dst.join("src/main.py").is_file());
    assert!(!dst.join("src/__pycache__").exists());
    assert!(!dst.join("src/temp.tmp").exists());
    assert!(!dst.join(".lock").exists()); // 新克隆版本应处于未锁定状态
}

// ==================== 6. 安全回收站 (.trash/) 与灾备归档 (.backup/) 测试 ====================

#[test]
fn test_trash_and_backup_disaster_recovery() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "Disaster-Recovery").unwrap();

    let v1_dir = root.join("cta_strat");
    file_ops::create_empty_version_dir(&v1_dir).unwrap();
    fs::write(v1_dir.join("strategy.py"), "print('cta')\n").unwrap();
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            name: "cta_strat".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "CTA".to_string(),
            created_at: "2026-08-26 15:00:00".to_string(),
            summary: "Summary".to_string(),
        },
    );
    index_mgr.write_index(root, &index).unwrap();

    // 1. 创建全库备份
    let backup_item = BackupEngine::create_backup(root, "Disaster-Recovery", Some("测试快照")).unwrap();
    assert!(root.join(".backup").join(&backup_item.filename).is_file());

    let backups = BackupEngine::list_backups(root).unwrap();
    assert_eq!(backups.len(), 1);
    assert_eq!(backups[0].note.as_deref(), Some("测试快照"));

    // 2. 移入回收站
    let meta = index.versions.get("v1").unwrap().clone();
    TrashManager::move_to_trash(root, "v1", &meta).unwrap();
    assert!(!v1_dir.exists());
    assert!(root.join(".trash").join("v1").is_dir());

    let trash_items = TrashManager::list_trash(root).unwrap();
    assert_eq!(trash_items.len(), 1);
    assert_eq!(trash_items[0].version_id, "v1");

    // 3. 从回收站还原
    let restored_meta = TrashManager::restore_from_trash(root, "v1", &mut index).unwrap();
    assert_eq!(restored_meta.title, "CTA");
    assert_eq!(restored_meta.name, "cta_strat");
    assert!(v1_dir.is_dir());
    assert!(!root.join(".trash").join("v1").exists());

    // 4. 模拟灾难性损坏并从 ZIP 备份还原
    fs::remove_dir_all(&v1_dir).unwrap();
    assert!(!v1_dir.exists());

    BackupEngine::restore_backup(root, &backup_item.filename).unwrap();
    assert!(root.join("cta_strat").join("strategy.py").is_file());
}

#[test]
fn test_empty_files_and_edge_case_diff() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();

    let v1_dir = root.join("edge_base");
    let v2_dir = root.join("edge_mod");

    fs::create_dir_all(v1_dir.join("src")).unwrap();
    fs::create_dir_all(v2_dir.join("src")).unwrap();

    // 两个空文件比对
    fs::write(v1_dir.join("src/empty.py"), "").unwrap();
    fs::write(v2_dir.join("src/empty.py"), "").unwrap();

    let diff_res = DiffEngine::compute_diff(root, "edge_base", "edge_mod", Some("src/empty.py")).unwrap();
    assert_eq!(diff_res.changed_files.len(), 1);
    assert_eq!(diff_res.changed_files[0].status, FileChangeStatus::Unchanged);

    let detail = diff_res.file_diff.unwrap();
    assert_eq!(detail.base_content, "");
    assert_eq!(detail.target_content, "");
}

#[test]
fn test_branch_management_and_tag_operations() {
    let tmp = tempdir().unwrap();
    let root = tmp.path();
    let index_mgr = IndexManager::new();
    let mut index = index_mgr.init_index(root, "BranchTest").unwrap();

    // 初始化版本
    index.versions.insert(
        "v1".to_string(),
        VersionMeta {
            name: "init_strat".to_string(),
            parents: vec![],
            branch: "main".to_string(),
            title: "Init".to_string(),
            created_at: "".to_string(),
            summary: "".to_string(),
        },
    );

    // 分支创建与指针指向
    index.branches.insert("main".to_string(), "v1".to_string());
    index.branches.insert("feature/test".to_string(), "v1".to_string());
    assert_eq!(index.branches.len(), 2);

    // 标签绑定与移除
    index.tags.insert("v1.0.0".to_string(), "v1".to_string());
    assert_eq!(index.tags.get("v1.0.0"), Some(&"v1".to_string()));

    index.tags.shift_remove("v1.0.0");
    assert!(!index.tags.contains_key("v1.0.0"));
}

static TEST_CFG_MUTEX: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn test_recent_workspace_add_remove_and_clean() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap();
    let tmp = tempdir().unwrap();
    let test_cfg = tmp.path().join("isolated_config.yaml");
    std::env::set_var("CARROTQUANT_VCS_CONFIG_PATH", test_cfg.to_str().unwrap());

    // 1. 添加记录
    let ws1 = tmp.path().join("ws1");
    let ws2 = tmp.path().join("ws2");
    fs::create_dir_all(&ws1).unwrap();
    fs::write(ws1.join("index.yaml"), "workspace_name: ws1").unwrap();

    let ws1_str = ws1.to_string_lossy().replace('\\', "/");
    let ws2_str = ws2.to_string_lossy().replace('\\', "/");

    WorkspaceManager::add_recent_workspace(&ws1_str).unwrap();
    WorkspaceManager::add_recent_workspace(&ws2_str).unwrap();

    let cfg = WorkspaceManager::load_global_config().unwrap();
    assert_eq!(cfg.recent_workspaces.len(), 2);
    assert_eq!(cfg.recent_workspaces[0], ws2_str);

    // 2. 清理无效路径（ws2 并没有 index.yaml）
    let cleaned = WorkspaceManager::remove_recent_workspace(None, true).unwrap();
    assert_eq!(cleaned.len(), 1);
    assert_eq!(cleaned[0], ws1_str);

    // 3. 精确单条删除 ws1
    let after_delete = WorkspaceManager::remove_recent_workspace(Some(&ws1_str), false).unwrap();
    assert_eq!(after_delete.len(), 0);

    // 4. 清理环境变量
    std::env::remove_var("CARROTQUANT_VCS_CONFIG_PATH");
}

#[test]
fn test_global_config_model_and_persistence_fields() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap();
    let tmp = tempdir().unwrap();
    let test_cfg = tmp.path().join("global_config_test.yaml");
    std::env::set_var("CARROTQUANT_VCS_CONFIG_PATH", test_cfg.to_str().unwrap());

    // 1. 默认值加载
    let default_cfg = WorkspaceManager::load_global_config().unwrap();
    assert_eq!(default_cfg.editor_command, "code");
    assert_eq!(default_cfg.server_port, 28888);
    assert_eq!(default_cfg.theme, "dark");
    assert_eq!(default_cfg.recent_workspaces.len(), 0);

    // 2. 修改并持久化
    let mut custom_cfg = default_cfg;
    custom_cfg.editor_command = "cursor".to_string();
    custom_cfg.server_port = 30000;
    custom_cfg.theme = "light".to_string();
    custom_cfg.recent_workspaces = vec!["D:/MyStrategies/Main".to_string(), "D:/MyStrategies/Alpha".to_string()];

    WorkspaceManager::save_global_config(&custom_cfg).unwrap();

    // 3. 重新加载并严格对比
    let loaded = WorkspaceManager::load_global_config().unwrap();
    assert_eq!(loaded, custom_cfg);

    // 4. 验证磁盘上的 YAML 格式
    let raw_content = fs::read_to_string(&test_cfg).unwrap();
    assert!(raw_content.contains("server_port: 30000"));
    assert!(raw_content.contains("editor_command: cursor"));
    assert!(raw_content.contains("theme: light"));

    std::env::remove_var("CARROTQUANT_VCS_CONFIG_PATH");
}

#[test]
fn test_open_and_close_workspace_flow() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap();
    let tmp = tempdir().unwrap();
    let ws_path = tmp.path().join("my_workspace");
    fs::create_dir_all(&ws_path).unwrap();

    let ws_mgr = WorkspaceManager::new();
    // 1. 默认未激活状态
    let init_overview = ws_mgr.get_overview().unwrap();
    assert!(!init_overview.active);
    assert_eq!(init_overview.workspace, None);

    // 2. 打开工作区
    let open_overview = ws_mgr.open_workspace(&ws_path).unwrap();
    assert!(open_overview.active);
    assert!(open_overview.workspace.is_some());

    // 3. 关闭工作区
    let closed_overview = ws_mgr.close_workspace().unwrap();
    assert!(!closed_overview.active);
    assert_eq!(closed_overview.workspace, None);
}

#[test]
fn test_reindex_self_healing_with_decoupled_names() {
    let _lock = TEST_CFG_MUTEX.lock().unwrap();
    let tmp = tempdir().unwrap();
    let ws_path = tmp.path().join("reindex_ws");
    fs::create_dir_all(&ws_path).unwrap();

    let ws_mgr = WorkspaceManager::new();
    ws_mgr.open_workspace(&ws_path).unwrap();

    // 1. 手动在磁盘创建两个未登记的策略目录
    let strat_a = ws_path.join("manual_alpha");
    let strat_b = ws_path.join("manual_trend");
    file_ops::create_empty_version_dir(&strat_a).unwrap();
    file_ops::create_empty_version_dir(&strat_b).unwrap();

    // 2. 执行 reindex 物理自愈
    let res = ws_mgr.reindex().unwrap();
    assert_eq!(res.scanned_count, 2);
    assert_eq!(res.fixed_nodes, 2);

    let overview = ws_mgr.get_overview().unwrap();
    let index = overview.workspace.unwrap();
    assert_eq!(index.versions.len(), 2);
    // 验证 reindex 同步 next_version_id == max_id + 1（不额外跳过流水号）
    assert_eq!(index.next_version_id, 3);

    // 验证分配了 v1, v2 并绑定了物理目录名
    let names: Vec<String> = index.versions.values().map(|m| m.name.clone()).collect();
    assert!(names.contains(&"manual_alpha".to_string()));
    assert!(names.contains(&"manual_trend".to_string()));

    // 3. 手动删除磁盘上的 manual_alpha
    fs::remove_dir_all(&strat_a).unwrap();

    // 4. 再次 reindex，验证悬空版本被清洗且祖父血统桥接
    let res2 = ws_mgr.reindex().unwrap();
    assert_eq!(res2.cleaned_broken_references.len(), 1);

    let overview2 = ws_mgr.get_overview().unwrap();
    let index2 = overview2.workspace.unwrap();
    assert_eq!(index2.versions.len(), 1);
    assert!(index2.next_version_id >= 2);
}

