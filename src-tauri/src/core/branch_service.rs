use std::path::Path;

use crate::core::file_ops;
use crate::core::index_manager::IndexManager;
use crate::core::lock_manager;
use crate::errors::VcsError;

/// 分支与标签领域服务（单一内核）
pub struct BranchService;

impl BranchService {
    /// 校验分支名称合法性（支持 UTF-8/中文与层级 `/`，禁首尾 `/`、`//`、`\`、`..`、空白、控制字符及保留引用名）
    pub fn validate_branch_name(name: &str) -> Result<(), VcsError> {
        let trimmed = name.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('/')
            || trimmed.ends_with('/')
            || trimmed.contains("//")
            || trimmed.contains('\\')
            || trimmed.contains("..")
            || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(VcsError::InvalidOperation(
                "分支名称不能为空，且不能包含空白、控制字符、反斜杠、'..'、首尾斜杠或连续 '//'"
                    .to_string(),
            ));
        }
        if file_ops::is_reserved_ref_name(trimmed) {
            return Err(VcsError::InvalidOperation(format!(
                "分支名称 '{}' 为保留引用名，禁止使用 HEAD 或 v{{N}} 形式",
                trimmed
            )));
        }
        Ok(())
    }

    /// 校验业务标签名称合法性（支持 UTF-8/中文；非空、禁路径分隔符、..、空白、控制字符及保留引用名）
    pub fn validate_tag_name(name: &str) -> Result<(), VcsError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(VcsError::InvalidOperation("标签名称不能为空".to_string()));
        }
        if trimmed.contains('/')
            || trimmed.contains('\\')
            || trimmed.contains("..")
            || trimmed.chars().any(|c| c.is_whitespace() || c.is_control())
        {
            return Err(VcsError::InvalidOperation(format!(
                "标签名称 '{}' 包含非法字符，不能包含空白、路径分隔符或 '..'",
                trimmed
            )));
        }
        if file_ops::is_reserved_ref_name(trimmed) {
            return Err(VcsError::InvalidOperation(format!(
                "标签名称 '{}' 为保留引用名，禁止使用 HEAD 或 v{{N}} 形式",
                trimmed
            )));
        }
        Ok(())
    }

    /// 创建分支（可选同时激活为 active_branch，单次事务原子完成）
    pub fn create_branch_with_options(
        ws_path: &Path,
        index_manager: &IndexManager,
        name: &str,
        target_version: Option<&str>,
        activate: bool,
    ) -> Result<(String, Option<String>), VcsError> {
        Self::validate_branch_name(name)?;
        let trimmed_name = name.trim().to_string();

        index_manager.mutate_index(ws_path, |index| {
            if index.branches.contains_key(&trimmed_name) {
                return Err(VcsError::AlreadyExists(format!(
                    "分支 '{}' 已存在",
                    trimmed_name
                )));
            }

            let target_ver = match target_version {
                None | Some("") => index.active_version.clone(),
                Some(v) => {
                    let trimmed = v.trim();
                    if trimmed.is_empty() {
                        return Err(VcsError::InvalidOperation(
                            "分支起点引用不能为空白字符串".to_string(),
                        ));
                    }
                    Some(IndexManager::resolve_ref(index, trimmed)?)
                }
            };

            index.branches.insert(trimmed_name.clone(), target_ver.clone());
            if activate {
                index.active_branch = trimmed_name.clone();
                index.active_version = target_ver;
            }
            Ok((index.active_branch.clone(), index.active_version.clone()))
        })
    }

    /// 创建分支（不切换当前活跃分支）
    pub fn create_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        name: &str,
        target_version: Option<&str>,
    ) -> Result<(), VcsError> {
        let _ = Self::create_branch_with_options(ws_path, index_manager, name, target_version, false)?;
        Ok(())
    }

    /// 重命名分支（拦截包含已锁定版本的分支改名）
    pub fn rename_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), VcsError> {
        Self::validate_branch_name(new_name)?;
        let trimmed_old = old_name.trim();
        let trimmed_new = new_name.trim();

        index_manager.mutate_index(ws_path, |index| {
            if !index.branches.contains_key(trimmed_old) {
                return Err(VcsError::BranchNotFound(trimmed_old.to_string()));
            }
            if index.branches.contains_key(trimmed_new) {
                return Err(VcsError::AlreadyExists(format!(
                    "分支 '{}' 已存在",
                    trimmed_new
                )));
            }

            // 软锁保护：若该分支下存在已锁定版本，拒绝批量改写其所属分支元数据
            for (ver_id, meta) in &index.versions {
                if meta.branch == trimmed_old {
                    let ver_dir = IndexManager::resolve_version_dir(ws_path, ver_id, meta)?;
                    if lock_manager::is_locked(&ver_dir) {
                        return Err(VcsError::VersionLocked(format!(
                            "分支 '{}' 下的版本 '{}' 已被锁定，无法重命名该分支",
                            trimmed_old, ver_id
                        )));
                    }
                }
            }

            let target_ver = index.branches.shift_remove(trimmed_old).unwrap();
            index.branches.insert(trimmed_new.to_string(), target_ver);

            for meta in index.versions.values_mut() {
                if meta.branch == trimmed_old {
                    meta.branch = trimmed_new.to_string();
                }
            }

            if index.active_branch == trimmed_old {
                index.active_branch = trimmed_new.to_string();
            }

            Ok(())
        })
    }

    /// 删除空分支（仍包含版本的分支须先迁移或删除版本，守住分支容器不变量）
    pub fn delete_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        name: &str,
    ) -> Result<(), VcsError> {
        let trimmed_name = name.trim();
        index_manager.mutate_index(ws_path, |index| {
            if !index.branches.contains_key(trimmed_name) {
                return Err(VcsError::BranchNotFound(trimmed_name.to_string()));
            }
            if index.branches.len() <= 1 {
                return Err(VcsError::InvalidOperation(
                    "不能删除工作区中仅存的唯一分支".to_string(),
                ));
            }
            if index.active_branch == trimmed_name {
                return Err(VcsError::InvalidOperation(
                    "不能删除当前正处于活跃状态的分支，请先切换到其他分支".to_string(),
                ));
            }
            if index.versions.values().any(|m| m.branch == trimmed_name) {
                return Err(VcsError::InvalidOperation(format!(
                    "分支 '{}' 仍包含版本，仅允许删除空分支（请先使用 'cqvcs meta -b' 迁移或删除该分支下的版本）",
                    trimmed_name
                )));
            }

            index.branches.shift_remove(trimmed_name);
            Ok(())
        })
    }

    /// 切换非分支引用指针（HEAD / v{N} / 目录名 / 标签；不动磁盘文件，与 switch -b 物理隔离防撞名）
    pub fn switch(
        ws_path: &Path,
        index_manager: &IndexManager,
        target: &str,
    ) -> Result<(String, Option<String>), VcsError> {
        let trimmed = target.trim();
        index_manager.mutate_index(ws_path, |index| {
            let ver_id = IndexManager::resolve_non_branch_ref(index, trimmed)?;
            let branch = IndexManager::set_active_version_in_index(index, &ver_id)?;
            Ok((branch, Some(ver_id)))
        })
    }

    /// 切换分支（存在则直接切换，不存在则新建并切换；对已存在分支显式拒绝额外 start_version）
    pub fn switch_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        branch_name: &str,
        start_version: Option<&str>,
    ) -> Result<(String, Option<String>), VcsError> {
        Self::validate_branch_name(branch_name)?;
        let trimmed_name = branch_name.trim().to_string();

        index_manager.mutate_index(ws_path, |index| {
            if let Some(target_ver) = index.branches.get(&trimmed_name).cloned() {
                if let Some(raw_start) = start_version {
                    return Err(VcsError::InvalidOperation(format!(
                        "分支 '{}' 已存在，不能再指定起点 '{}'",
                        trimmed_name,
                        raw_start.trim()
                    )));
                }
                if let Some(ver_id) = target_ver.as_deref() {
                    if !index.versions.contains_key(ver_id) {
                        return Err(VcsError::VersionNotFound(format!(
                            "分支 '{}' 指向的版本 '{}' 不存在",
                            trimmed_name, ver_id
                        )));
                    }
                }
                index.active_branch = trimmed_name;
                index.active_version = target_ver;
                return Ok((index.active_branch.clone(), index.active_version.clone()));
            }

            let target_ver = match start_version {
                None | Some("") => index.active_version.clone(),
                Some(v) => {
                    let trimmed = v.trim();
                    if trimmed.is_empty() {
                        return Err(VcsError::InvalidOperation(
                            "分支起点引用不能为空白字符串".to_string(),
                        ));
                    }
                    Some(IndexManager::resolve_ref(index, trimmed)?)
                }
            };
            index.branches.insert(trimmed_name.clone(), target_ver.clone());
            index.active_branch = trimmed_name;
            index.active_version = target_ver;
            Ok((index.active_branch.clone(), index.active_version.clone()))
        })
    }

    /// 设置业务标签（已存在且指向不同版本时默认拒绝，须显式传 force = true 覆盖）
    pub fn set_tag(
        ws_path: &Path,
        index_manager: &IndexManager,
        tag_name: &str,
        version_ref: &str,
        force: bool,
    ) -> Result<String, VcsError> {
        Self::validate_tag_name(tag_name)?;
        let trimmed_tag = tag_name.trim().to_string();

        index_manager.mutate_index(ws_path, |index| {
            let resolved_ver = IndexManager::resolve_ref(index, version_ref)?;

            if let Some(existing) = index.tags.get(&trimmed_tag) {
                if existing != &resolved_ver && !force {
                    return Err(VcsError::AlreadyExists(format!(
                        "标签 '{}' 已指向版本 '{}'，如需覆盖至 '{}' 请显式指定 --force (force: true)",
                        trimmed_tag, existing, resolved_ver
                    )));
                }
            }

            index.tags.insert(trimmed_tag, resolved_ver.clone());
            Ok(resolved_ver)
        })
    }

    /// 删除业务标签
    pub fn delete_tag(
        ws_path: &Path,
        index_manager: &IndexManager,
        tag_name: &str,
    ) -> Result<(), VcsError> {
        let trimmed_tag = tag_name.trim();
        index_manager.mutate_index(ws_path, |index| {
            if index.tags.shift_remove(trimmed_tag).is_none() {
                return Err(VcsError::TagNotFound(trimmed_tag.to_string()));
            }
            Ok(())
        })
    }
}
