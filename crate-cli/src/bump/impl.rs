use super::*;

/// Static methods for [`BumpRunner`].
impl BumpRunner {
    /// Read and update version in Cargo.toml
    ///
    /// Three repository architectures are supported:
    ///
    /// - Shared-version monorepo (`[workspace.package].version` present): the
    ///   workspace root version is bumped; run `sync` to propagate it.
    /// - Virtual workspace (no root `[package]`, members carry independent
    ///   versions): every member's own version is bumped and local path
    ///   dependency versions are realigned in one pass.
    /// - Non-monorepo single crate (plain `[package].version`): the crate
    ///   version is bumped.
    ///
    /// The edit is applied on a `toml_edit::DocumentMut`, so comments, key
    /// order and inline-table formatting outside the version value are
    /// preserved byte-for-byte.
    ///
    /// # Arguments
    ///
    /// - `&str` - Path to Cargo.toml file
    /// - `&BumpVersionType` - Type of version bump to apply
    ///
    /// # Returns
    ///
    /// - `Result<String, Box<dyn error::Error>>` - The new version string, a
    ///   workspace bump summary, or an error
    pub async fn execute_bump(
        manifest_path: &str,
        bump_type: &BumpVersionType,
    ) -> Result<String, Box<dyn error::Error>> {
        let path: &Path = Path::new(manifest_path);
        let content: String = fs::read_to_string(path)?;
        if let Some((version_string, updated)) = fast_bump_manifest_version(&content, bump_type) {
            fs::write(path, updated)?;
            return Ok(version_string);
        }
        let mut doc: DocumentMut = parse_manifest_doc(path, &content)?;
        let has_workspace_version: bool = doc
            .get(TOML_WORKSPACE)
            .and_then(|workspace: &Item| workspace.get(TOML_PACKAGE))
            .and_then(|package: &Item| package.get(TOML_VERSION))
            .is_some();
        let has_root_package: bool = doc.get(TOML_PACKAGE).is_some();
        let has_members: bool = doc
            .get(TOML_WORKSPACE)
            .and_then(|workspace: &Item| workspace.get(TOML_MEMBERS))
            .and_then(|members_item: &Item| members_item.as_array())
            .is_some_and(|members: &Array| !members.is_empty());
        if !has_workspace_version && !has_root_package && has_members {
            return bump_workspace_members(path, &mut doc, bump_type).await;
        }
        let version_slot: &mut Item = if let Some(slot) = doc
            .get_mut(TOML_WORKSPACE)
            .and_then(|workspace: &mut Item| workspace.as_table_like_mut())
            .and_then(|workspace: &mut dyn TableLike| workspace.get_mut(TOML_PACKAGE))
            .and_then(|package: &mut Item| package.as_table_like_mut())
            .and_then(|package: &mut dyn TableLike| package.get_mut(TOML_VERSION))
        {
            slot
        } else if has_root_package {
            doc.get_mut(TOML_PACKAGE)
                .and_then(|package: &mut Item| package.as_table_like_mut())
                .and_then(|package: &mut dyn TableLike| package.get_mut(TOML_VERSION))
                .ok_or_else(|| -> Box<dyn error::Error> { ERROR_PACKAGE_VERSION_MISSING.into() })?
        } else {
            return Err(ERROR_NO_VERSION_SLOT.into());
        };
        let version_str: String = version_slot
            .as_str()
            .ok_or_else(|| -> Box<dyn error::Error> { ERROR_VERSION_NOT_STRING.into() })?
            .to_string();
        let version: Version =
            parse_version(&version_str).ok_or_else(|| -> Box<dyn error::Error> {
                format!("failed to parse version: {}", version_str).into()
            })?;
        let bumped: Version = bump_version(&version, bump_type);
        let version_string: String = version_to_string(&bumped);
        set_item_string_preserving_decor(version_slot, &version_string);
        write(path, doc.to_string()).await?;
        Ok(version_string)
    }
}
