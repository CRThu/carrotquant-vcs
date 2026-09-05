use std::path::Path;

use crate::core::index_manager::IndexManager;
use crate::errors::VcsError;

/// 分支与标签领域服务（单一内核）
pub struct BranchService;

impl BranchService {
    /// 校验分支名称合法性
    pub fn validate_branch_name(name: &str) -> Result<(), VcsError> {
        let trimmed = name.trim();
        if trimmed.is_empty()
            || !trimmed
                .chars()
                .all(|c| c.is_alphanumeric() || c == '_' || c == '-' || c == '/')
        {
            return Err(VcsError::InvalidOperation(
                "分支名称仅支持英文字母、数字、下划线、连字符与斜杠(/)".to_string(),
            ));
        }
        Ok(())
    }

    /// 创建分支
    pub fn create_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        name: &str,
        target_version: Option<&str>,
    ) -> Result<(), VcsError> {
        Self::validate_branch_name(name)?;
        let mut index = index_manager.read_index(ws_path)?;

        let trimmed_name = name.trim().to_string();
        if index.branches.contains_key(&trimmed_name) {
            return Err(VcsError::InvalidOperation(format!(
                "分支 '{}' 已存在",
                trimmed_name
            )));
        }

        let target_ver = match target_version {
            Some(v) if !v.is_empty() => {
                if !index.versions.contains_key(v) {
                    return Err(VcsError::VersionNotFound(v.to_string()));
                }
                v.to_string()
            }
            _ => index.active_version.clone().unwrap_or_default(),
        };

        index.branches.insert(trimmed_name, target_ver);
        index_manager.write_index(ws_path, &index)?;
        Ok(())
    }

    /// 重命名分支
    pub fn rename_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        old_name: &str,
        new_name: &str,
    ) -> Result<(), VcsError> {
        Self::validate_branch_name(new_name)?;
        let mut index = index_manager.read_index(ws_path)?;

        let trimmed_old = old_name.trim();
        let trimmed_new = new_name.trim();

        if !index.branches.contains_key(trimmed_old) {
            return Err(VcsError::BranchNotFound(trimmed_old.to_string()));
        }
        if index.branches.contains_key(trimmed_new) {
            return Err(VcsError::InvalidOperation(format!(
                "分支 '{}' 已存在",
                trimmed_new
            )));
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

        index_manager.write_index(ws_path, &index)?;
        Ok(())
    }

    /// 删除分支
    pub fn delete_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        name: &str,
    ) -> Result<(), VcsError> {
        let mut index = index_manager.read_index(ws_path)?;
        let trimmed_name = name.trim();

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

        index.branches.shift_remove(trimmed_name);
        index_manager.write_index(ws_path, &index)?;
        Ok(())
    }

    /// 检出切换分支或策略版本（返回检出后的 (active_branch, active_version)）
    pub fn checkout(
        ws_path: &Path,
        index_manager: &IndexManager,
        target: &str,
    ) -> Result<(String, Option<String>), VcsError> {
        let mut index = index_manager.read_index(ws_path)?;
        let trimmed = target.trim();

        // 1. 优先匹配分支名
        if let Some(target_ver) = index.branches.get(trimmed) {
            index.active_branch = trimmed.to_string();
            if !target_ver.is_empty() {
                index.active_version = Some(target_ver.clone());
            }
            let res = (index.active_branch.clone(), index.active_version.clone());
            index_manager.write_index(ws_path, &index)?;
            return Ok(res);
        }

        // 2. 其次匹配版本 ID 或版本物理名称
        let mut matched_ver_id = None;
        if index.versions.contains_key(trimmed) {
            matched_ver_id = Some(trimmed.to_string());
        } else {
            for (vid, meta) in &index.versions {
                if meta.name == trimmed {
                    matched_ver_id = Some(vid.clone());
                    break;
                }
            }
        }

        if let Some(ver_id) = matched_ver_id {
            let branch = index.versions.get(&ver_id).unwrap().branch.clone();
            index.active_version = Some(ver_id.clone());
            index.active_branch = branch.clone();
            let res = (branch, Some(ver_id));
            index_manager.write_index(ws_path, &index)?;
            return Ok(res);
        }

        Err(VcsError::VersionNotFound(format!(
            "未找到分支或版本 '{}'",
            trimmed
        )))
    }

    /// 创建并切换新分支
    pub fn checkout_new_branch(
        ws_path: &Path,
        index_manager: &IndexManager,
        new_branch_name: &str,
        start_version: Option<&str>,
    ) -> Result<(String, Option<String>), VcsError> {
        Self::create_branch(ws_path, index_manager, new_branch_name, start_version)?;
        Self::checkout(ws_path, index_manager, new_branch_name)
    }

    /// 设置业务标签
    pub fn set_tag(
        ws_path: &Path,
        index_manager: &IndexManager,
        tag_name: &str,
        version_id: &str,
    ) -> Result<(), VcsError> {
        let mut index = index_manager.read_index(ws_path)?;
        let trimmed_tag = tag_name.trim();
        let trimmed_ver = version_id.trim();

        if !index.versions.contains_key(trimmed_ver) {
            return Err(VcsError::VersionNotFound(trimmed_ver.to_string()));
        }

        index
            .tags
            .insert(trimmed_tag.to_string(), trimmed_ver.to_string());
        index_manager.write_index(ws_path, &index)?;
        Ok(())
    }

    /// 删除业务标签
    pub fn delete_tag(
        ws_path: &Path,
        index_manager: &IndexManager,
        tag_name: &str,
    ) -> Result<(), VcsError> {
        let mut index = index_manager.read_index(ws_path)?;
        let trimmed_tag = tag_name.trim();

        if index.tags.shift_remove(trimmed_tag).is_none() {
            return Err(VcsError::TagNotFound(trimmed_tag.to_string()));
        }

        index_manager.write_index(ws_path, &index)?;
        Ok(())
    }
}
