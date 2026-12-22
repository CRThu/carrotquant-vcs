use axum::{
    body::{to_bytes, Body},
    http::{Request, StatusCode},
};
use serde_json::{json, Value};
use std::sync::Arc;
use tempfile::tempdir;
use tower::ServiceExt;

use carrotquant_vcs_lib::api::AppState;
use carrotquant_vcs_lib::api::create_router;
use carrotquant_vcs_lib::core::workspace::WorkspaceManager;

use std::sync::Mutex;
static TEST_MUTEX: Mutex<()> = Mutex::new(());

async fn setup_test_app() -> (axum::Router, tempfile::TempDir, std::sync::MutexGuard<'static, ()>) {
    let guard = TEST_MUTEX.lock().unwrap();
    let tmp = tempdir().unwrap();
    // 环境变量隔离测试配置，确保不会污染宿主机 ~/.carrotquant/vcs/config.yaml
    let test_config_path = tmp.path().join("test_config.yaml");
    std::env::set_var("CARROTQUANT_VCS_CONFIG_PATH", test_config_path.to_str().unwrap());

    let ws_mgr = Arc::new(WorkspaceManager::new());
    // 打开测试工作区
    ws_mgr.open_workspace(tmp.path()).unwrap();

    let state = Arc::new(AppState { ws_mgr });
    let app = create_router(state);
    (app, tmp, guard)
}

#[tokio::test]
async fn test_api_workspace_and_branches_flow() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 1. GET /api/v1/workspace
    let req = Request::builder()
        .uri("/api/v1/workspace")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(val["active"], true);

    // 2. POST /api/v1/versions (新建基础版本 base -> 逻辑 ID: v1)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "base",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "基准策略",
                "summary": "双均线"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ver["id"], "v1");
    assert_eq!(ver["meta"]["name"], "base");
    assert_eq!(ver["meta"]["title"], "基准策略");
    assert!(tmp.path().join("base").is_dir());

    // 3. POST /api/v1/versions (派生 rsi -> 逻辑 ID: v2)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "rsi",
                "branch": "feature/rsi",
                "parent": "v1",
                "is_empty": false,
                "title": "RSI 过滤",
                "summary": "RSI 震荡"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ver2: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ver2["id"], "v2");
    assert_eq!(ver2["meta"]["name"], "rsi");

    // 4. POST /api/v1/versions (派生 atr -> 逻辑 ID: v3)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "atr",
                "branch": "feature/atr",
                "parent": "v1",
                "is_empty": false,
                "title": "ATR 止损",
                "summary": "ATR 止损"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ver3: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ver3["id"], "v3");

    // 5. POST /api/v1/versions/merge (重复父版本必须被拒绝返回 400)
    let req_dup = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "combo_dup",
                "branch": "main",
                "parents": ["v2", "v2"],
                "title": "重复父版本"
            })
            .to_string(),
        ))
        .unwrap();
    let res_dup = app.clone().oneshot(req_dup).await.unwrap();
    assert_eq!(res_dup.status(), StatusCode::BAD_REQUEST);

    // 5. POST /api/v1/versions/merge (多父合并演进 -> 逻辑 ID: v4)
    let req = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "combo",
                "branch": "main",
                "parents": ["v2", "v3"],
                "seed_parent": "v2",
                "title": "双特性合并",
                "summary": "人工重构融合"
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let merge_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(merge_ver["id"], "v4");
    assert_eq!(merge_ver["meta"]["name"], "combo");
    assert_eq!(merge_ver["meta"]["parents"].as_array().unwrap().len(), 2);

    // 5.1 物理重命名测试 PATCH /api/v1/versions/v1 (将 base 重命名为 new_base)
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "new_base",
                "title": "重命名后的基准模型"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let renamed_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(renamed_ver["meta"]["name"], "new_base");
    assert_eq!(renamed_ver["meta"]["title"], "重命名后的基准模型");
    assert!(tmp.path().join("new_base").is_dir());
    assert!(!tmp.path().join("base").exists());

    // 5.2 重命名防同名冲突测试 (尝试将 v2 重命名为已存在的 new_base -> 应被拦截返回 400)
    let req = Request::builder()
        .uri("/api/v1/versions/v2")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "new_base"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 6. GET /api/v1/diff (写入真实文件，避免空目录弱断言假阳性；v1 已于步骤 5.1 重命名为 new_base)
    std::fs::create_dir_all(tmp.path().join("new_base/src")).unwrap();
    std::fs::create_dir_all(tmp.path().join("combo/src")).unwrap();
    std::fs::write(tmp.path().join("new_base/src/strategy.py"), "print('v1')\n").unwrap();
    std::fs::write(tmp.path().join("combo/src/strategy.py"), "print('v4')\n").unwrap();
    let req = Request::builder()
        .uri("/api/v1/diff?base=v1&target=v4&path=src/strategy.py")
        .method("GET")
        .body(Body::empty())
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let diff: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(diff["base_version"], "v1");
    assert_eq!(diff["target_version"], "v4");
    assert_eq!(diff["file_diff"]["base_content"], "print('v1')\n");
    assert_eq!(diff["file_diff"]["target_content"], "print('v4')\n");

    // 7. POST /api/v1/versions (留空名称与标题自动 Fallback 测试)
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "",
                "branch": "main",
                "parent": "v4",
                "is_empty": false,
                "title": "",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let fallback_ver: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(fallback_ver["id"], "v5");
    assert_eq!(fallback_ver["meta"]["name"], "strategy_v5");
    assert_eq!(fallback_ver["meta"]["title"], "未命名版本v5");

    // 8. POST /api/v1/versions/merge (合并模式下留空名称与标题自动 Fallback 测试)
    let req = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "",
                "branch": "main",
                "parents": ["v4", "v5"],
                "seed_parent": "v5",
                "title": "",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();

    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let fallback_merge: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(fallback_merge["id"], "v6");
    assert_eq!(fallback_merge["meta"]["name"], "merge_v6");
    assert_eq!(fallback_merge["meta"]["title"], "未命名版本v6");
}

#[tokio::test]
async fn test_api_locks_and_trash_and_tags_lifecycle() {
    let (app, _tmp, _guard) = setup_test_app().await;

    // 1. 创建 test -> 逻辑 ID: v1
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "test_strat",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "测试",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();
    let _ = app.clone().oneshot(req).await.unwrap();

    // 2. 锁定版本 POST /api/v1/versions/v1/lock
    let req = Request::builder()
        .uri("/api/v1/versions/v1/lock")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 2.1 尝试重命名或修改已锁定的版本 -> 应被拦截并返回 403 Forbidden
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "illegal_rename_locked"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 3. 尝试删除被锁定的版本 -> 应被拦截并返回 403 Forbidden
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::FORBIDDEN);

    // 4. 解锁版本 DELETE /api/v1/versions/v1/lock
    let req = Request::builder()
        .uri("/api/v1/versions/v1/lock")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 5. 绑定业务标签 POST /api/v1/tags
    let req = Request::builder()
        .uri("/api/v1/tags")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "live_production",
                "version_id": "v1"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 查询标签 GET /api/v1/tags
    let req = Request::builder()
        .uri("/api/v1/tags")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let tags: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(tags["live_production"], "v1");

    // 6. 安全删除未锁定版本 DELETE /api/v1/versions/v1
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 7. 查询回收站 GET /api/v1/trash
    let req = Request::builder()
        .uri("/api/v1/trash")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let trash: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(trash["items"].as_array().unwrap().len(), 1);

    // 8. 从回收站还原 POST /api/v1/trash/v1/restore
    let req = Request::builder()
        .uri("/api/v1/trash/v1/restore")
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 9. 验证版本重新就绪 GET /api/v1/versions/v1
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
}

#[tokio::test]
async fn test_api_backups_and_raw_files_and_settings() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 创建策略版本 -> 逻辑 ID: v1, 物理名称: raw_test
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "raw_test",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "Raw测试",
                "summary": "测试流式输出"
            })
            .to_string(),
        ))
        .unwrap();
    let _ = app.clone().oneshot(req).await.unwrap();

    // 1. 创建全库备份 POST /api/v1/backups
    let req = Request::builder()
        .uri("/api/v1/backups")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(json!({ "note": "集成测试备份" }).to_string()))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let backup_info: Value = serde_json::from_slice(&body).unwrap();
    let filename = backup_info["filename"].as_str().unwrap().to_string();

    // 2. 模拟灾难并还原 POST /api/v1/backups/:filename/restore
    let req = Request::builder()
        .uri(format!("/api/v1/backups/{}/restore", filename))
        .method("POST")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 3. 测试文件列表与 Raw 流式输出 GET /api/v1/versions/v1/files
    let req = Request::builder()
        .uri("/api/v1/versions/v1/files")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 写入一个二进制测试图片到物理目录 raw_test
    let png_path = tmp.path().join("raw_test").join("artifacts").join("chart.png");
    std::fs::create_dir_all(png_path.parent().unwrap()).unwrap();
    std::fs::write(&png_path, vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A]).unwrap();

    // GET /api/v1/versions/v1/files/raw?path=artifacts/chart.png
    let req = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=artifacts/chart.png")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    assert_eq!(res.headers().get("content-type").unwrap(), "image/png");

    // 3.1 测试系统目录浏览 GET /api/v1/system/browse-dirs
    let req = Request::builder()
        .uri(format!("/api/v1/system/browse-dirs?path={}", tmp.path().to_string_lossy()))
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let dirs_json: serde_json::Value = serde_json::from_slice(&body).unwrap();
    assert!(dirs_json["entries"].is_array());
    assert!(dirs_json["drives"].is_array());

    // 4. 测试配置读取与修改
    // GET /api/v1/workspace/config
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // PATCH /api/v1/workspace/config
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "workspace_name": "CarrotQuant-New-CTA"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 再次查询
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let ws_cfg: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(ws_cfg["workspace_name"], "CarrotQuant-New-CTA");
}

#[tokio::test]
async fn test_api_error_responses_and_edge_cases() {
    let (app, _tmp, _guard) = setup_test_app().await;

    // 1. 查询不存在的版本 -> 404 NOT_FOUND
    let req = Request::builder()
        .uri("/api/v1/versions/v999_nonexistent")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);

    // 2. 创建非法名称的版本（含特殊字符与空格）-> 400 BAD_REQUEST
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "invalid name with space!",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "Invalid",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 3. 多父合并少于 2 个节点 -> 400 BAD_REQUEST
    let req = Request::builder()
        .uri("/api/v1/versions/merge")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "merge_test",
                "branch": "main",
                "parents": ["v1_base"],
                "seed_parent": null,
                "title": "Invalid Merge",
                "summary": ""
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::BAD_REQUEST);

    // 4. 删除不存在的标签 -> 404 NOT_FOUND
    let req = Request::builder()
        .uri("/api/v1/tags/nonexistent_tag")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn test_api_health_and_recent_workspaces_management() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 1. GET /api/v1/health
    let req = Request::builder()
        .uri("/api/v1/health")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(val["status"], "ok");

    // 2. GET /api/v1/workspace/recent
    let req = Request::builder()
        .uri("/api/v1/workspace/recent")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert!(val.as_array().unwrap().len() >= 1);

    // 3. DELETE /api/v1/workspace/recent?path=... (单条删除)
    let ws_path = tmp.path().to_string_lossy().replace('\\', "/");
    let req = Request::builder()
        .uri(format!("/api/v1/workspace/recent?path={}", ws_path))
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert!(!val.as_array().unwrap().iter().any(|v| v.as_str() == Some(&ws_path)));

    // 4. DELETE /api/v1/workspace/recent (清空全部)
    let req = Request::builder()
        .uri("/api/v1/workspace/recent")
        .method("DELETE")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let val: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(val.as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn test_api_global_config_full_lifecycle_and_persistence() {
    let (app, _tmp, _guard) = setup_test_app().await;

    // 1. GET /api/v1/config (读取全部 5 个字段初始状态)
    let req = Request::builder()
        .uri("/api/v1/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let initial_cfg: Value = serde_json::from_slice(&body).unwrap();
    assert!(initial_cfg["recent_workspaces"].is_array());
    assert_eq!(initial_cfg["editor_command"], "code");
    assert_eq!(initial_cfg["server_port"], 28888);
    assert_eq!(initial_cfg["theme"], "dark");

    // 2. PUT /api/v1/config (全量更新配置各项)
    let req = Request::builder()
        .uri("/api/v1/config")
        .method("PUT")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "editor_command": "pycharm64.exe",
                "server_port": 29999,
                "theme": "light"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 3. GET /api/v1/config (验证更新后的每一项)
    let req = Request::builder()
        .uri("/api/v1/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let body = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    let updated_cfg: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(updated_cfg["editor_command"], "pycharm64.exe");
    assert_eq!(updated_cfg["server_port"], 29999);
    assert_eq!(updated_cfg["theme"], "light");

    // 4. 物理磁盘真相校验 (从物理 YAML 文件直读反序列化)
    let config_file_path = std::env::var("CARROTQUANT_VCS_CONFIG_PATH").unwrap();
    let yaml_raw = std::fs::read_to_string(&config_file_path).unwrap();
    let disk_cfg: carrotquant_vcs_lib::models::GlobalConfig = serde_yaml::from_str(&yaml_raw).unwrap();
    assert_eq!(disk_cfg.editor_command, "pycharm64.exe");
    assert_eq!(disk_cfg.server_port, 29999);
    assert_eq!(disk_cfg.theme, "light");
}

#[tokio::test]
async fn test_api_metric_profiles_and_html_raw_stream() {
    let (app, tmp, _guard) = setup_test_app().await;

    // 1. 创建版本 v1 并写入嵌套 JSON 指标与离线 HTML 产物
    let req = Request::builder()
        .uri("/api/v1/versions")
        .method("POST")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "name": "exp_alpha",
                "branch": "main",
                "parent": null,
                "is_empty": true,
                "title": "Exp Alpha",
                "summary": "Nested metrics & HTML"
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    let out_dir = tmp.path().join("exp_alpha").join("out");
    std::fs::create_dir_all(&out_dir).unwrap();
    std::fs::write(
        out_dir.join("summary.json"),
        json!({
            "meta": { "kind": "kind_a" },
            "stats": { "score": 2.15, "rate": 0.42 }
        })
        .to_string(),
    )
    .unwrap();
    let html_body = "<!doctype html><html><body><h1>Report</h1></body></html>";
    std::fs::write(out_dir.join("report.html"), html_body).unwrap();

    // 2. PATCH /api/v1/workspace/config 配置 match_key + profiles
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("PATCH")
        .header("Content-Type", "application/json")
        .body(Body::from(
            json!({
                "metric_display": {
                    "source_file": "out/summary.json",
                    "match_key": "meta.kind",
                    "fields": [{ "key": "stats.score", "label": "Score", "format": "number" }],
                    "profiles": {
                        "kind_a": [
                            { "key": "stats.score", "label": "Score", "format": "number" },
                            { "key": "stats.rate", "label": "Rate", "format": "percent" }
                        ]
                    }
                }
            })
            .to_string(),
        ))
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);

    // 3. GET /api/v1/workspace/config 校验持久化结果
    let req = Request::builder()
        .uri("/api/v1/workspace/config")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let cfg_val: Value = serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(cfg_val["metric_display"]["match_key"], "meta.kind");
    assert_eq!(cfg_val["metric_display"]["profiles"]["kind_a"][1]["key"], "stats.rate");

    // 4. GET /api/v1/versions/v1 校验已加载嵌套 metrics JSON
    let req = Request::builder()
        .uri("/api/v1/versions/v1")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ver_val: Value = serde_json::from_slice(&to_bytes(res.into_body(), usize::MAX).await.unwrap()).unwrap();
    assert_eq!(ver_val["metrics"]["meta"]["kind"], "kind_a");
    assert_eq!(ver_val["metrics"]["stats"]["rate"], 0.42);

    // 5. GET /api/v1/versions/v1/files/raw?path=out/report.html 校验 text/html MIME 与内容
    let req = Request::builder()
        .uri("/api/v1/versions/v1/files/raw?path=out%2Freport.html")
        .method("GET")
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    assert_eq!(res.status(), StatusCode::OK);
    let ct = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(ct.contains("text/html"), "expected text/html, got: {}", ct);
    let nosniff = res
        .headers()
        .get("x-content-type-options")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(nosniff, "nosniff");
    let csp = res
        .headers()
        .get("content-security-policy")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        csp.contains("connect-src 'none'"),
        "expected CSP connect-src 'none', got: {}",
        csp
    );
    let raw_bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
    assert_eq!(std::str::from_utf8(&raw_bytes).unwrap(), html_body);
}

