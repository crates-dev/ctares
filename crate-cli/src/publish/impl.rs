use super::*;

/// Static methods for [`PublishRunner`].
impl PublishRunner {
    /// Resolve the publish order for a workspace: `[workspace.members]`
    /// declaration order, with the root package (if any) placed at its
    /// topological position, validated against local dependency constraints.
    ///
    /// # Arguments
    ///
    /// - `&str` - Path to the workspace root Cargo.toml
    ///
    /// # Returns
    ///
    /// - `Result<Vec<Package>, PublishError>` - Ordered packages, or an
    ///   error when the members order violates a local dependency.
    pub async fn resolve_publish_order(manifest_path: &str) -> Result<Vec<Package>, PublishError> {
        let workspace_manifest: &Path = Path::new(manifest_path);
        let (mut packages, has_root_package) = discover_packages(workspace_manifest).await?;
        if has_root_package {
            position_root_package(&mut packages)?;
        }
        validate_publish_order(&packages)?;
        Ok(packages)
    }

    /// Check whether `cargo publish` stderr indicates the package version is
    /// already present on the registry (a success case for idempotent
    /// re-runs).
    ///
    /// A version that is already live is not a failure: the artifact the caller
    /// asked for is on the registry, so the release has achieved what it came
    /// for. Republishing a live version is refused by the registry rather than
    /// allowed to overwrite it, which makes a re-run fail on the 24 crates that
    /// shipped before the rate limit refused the remaining three. Treating the
    /// refusal as success is what lets a re-run converge on the whole workspace
    /// instead of stalling on work already done.
    ///
    /// # Arguments
    ///
    /// - `&str` - cargo publish stderr output
    ///
    /// # Returns
    ///
    /// - `bool` - True when the output reports the version is already published
    pub fn is_already_published(stderr: &str) -> bool {
        stderr.contains(STDERR_ALREADY_EXISTS_ON)
            || stderr.contains(STDERR_ALREADY_BEEN_UPLOADED)
            || stderr.contains(STDERR_IS_ALREADY_PUBLISHED)
    }

    /// Check whether `cargo publish` stderr reports a registry rate-limit
    /// refusal rather than a fault that retrying cannot fix.
    ///
    /// crates.io meters **new** crate names on its own schedule: a small burst
    /// allowance, then roughly one name per ten minutes. Once a workspace
    /// publishes more new names than the burst allows, every further name is
    /// refused with a deadline embedded in the message. That deadline is
    /// already longer than any exponential backoff, so a retry that ignores it
    /// only spends the budget and fails again — this is the class of failure
    /// that must wait out the deadline the registry handed back.
    ///
    /// # Arguments
    ///
    /// - `&str` - cargo publish stderr output
    ///
    /// # Returns
    ///
    /// - `bool` - True when the output reports a registry rate limit
    pub fn is_rate_limited(stderr: &str) -> bool {
        stderr.contains(STDERR_TOO_MANY_REQUESTS) || stderr.contains(STDERR_TOO_MANY_NEW_CRATES)
    }

    /// Parse the RFC 2822 retry deadline crates.io embeds in a refusal.
    ///
    /// The message reads `Please try again after Tue, 29 Sep 2026 04:55:57 GMT`,
    /// where the day-of-week prefix and the `GMT` suffix are noise. A timestamp
    /// that does not match that shape yields `None` so the caller falls back to
    /// the conservative floor instead of guessing a shorter wait.
    ///
    /// # Arguments
    ///
    /// - `&str` - cargo publish stderr output
    ///
    /// # Returns
    ///
    /// - `Option<u64>` - Seconds to wait, or `None` when no deadline is present
    pub fn parse_rate_limit_wait_secs(stderr: &str) -> Option<u64> {
        let start: usize = stderr.find(STDERR_TRY_AGAIN_AFTER)? + STDERR_TRY_AGAIN_AFTER.len();
        let end: usize = start + stderr[start..].find(STDERR_TRY_AGAIN_AFTER_END)?;
        let timestamp: &str = stderr[start..end].trim();
        let mut tokens: SplitWhitespace<'_> = timestamp.split_whitespace();
        let _: &str = tokens.next()?;
        let day: i64 = tokens
            .next()?
            .trim_end_matches(DAY_FIELD_SUFFIX)
            .parse()
            .ok()?;
        let month_token: &str = tokens.next()?;
        let month: i64 = MONTH_ABBREVIATIONS
            .iter()
            .position(|name: &&str| *name == month_token)? as i64
            + 1;
        let year: i64 = tokens.next()?.parse().ok()?;
        let mut clock_fields: Split<'_, char> = tokens.next()?.split(CLOCK_FIELD_SEPARATOR);
        let hour: i64 = clock_fields.next()?.parse().ok()?;
        let minute: i64 = clock_fields.next()?.parse().ok()?;
        let second: i64 = clock_fields.next()?.parse().ok()?;
        let day_start: i64 = civil_to_days(year, month, day) * SECONDS_PER_DAY;
        let deadline: i64 =
            day_start + hour * SECONDS_PER_HOUR + minute * SECONDS_PER_MINUTE + second;
        let now: i64 = SystemTime::now().duration_since(UNIX_EPOCH).ok()?.as_secs() as i64;
        let remaining: i64 = deadline - now;
        // A parsed deadline is honoured as given, in either direction: a window
        // the registry says is shorter than the skew allowance is already open
        // on arrival, and a guess would only extend a wait it priced precisely.
        // The floor is for the unreadable message, handled by the caller.
        let bounded: i64 = remaining.clamp(0, RATE_LIMIT_MAX_WAIT_SECS as i64);
        Some(bounded as u64 + RATE_LIMIT_SKEW_SECS)
    }

    /// Execute publish command for all packages in workspace
    ///
    /// Publishes in `[workspace.members]` declaration order with the root
    /// package (if any) last, after validating the order against local
    /// dependency constraints.
    ///
    /// # Arguments
    ///
    /// - `&str` - Path to workspace Cargo.toml
    /// - `u32` - Maximum retry attempts per package
    ///
    /// # Returns
    ///
    /// - `Result<Vec<PublishResult>, PublishError>` - Results for all packages
    pub async fn execute_publish(
        manifest_path: &str,
        max_retries: u32,
    ) -> Result<Vec<PublishResult>, PublishError> {
        let path: &Path = Path::new(manifest_path);
        let path: &Path = match path.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent,
            _ => Path::new("."),
        };
        let workspace_manifest: PathBuf = path.join(CARGO_TOML);
        let sync_report: SyncReport =
            match SyncRunner::execute_sync(workspace_manifest.to_str().unwrap_or(CARGO_TOML)).await
            {
                Ok(report) => report,
                Err(error) => return Err(PublishError::SyncFailed(error)),
            };
        if sync_report.file_changed {
            log::info!(
                "publish: synced workspace dependencies ({} renamed, {} versioned) to v{}",
                sync_report.renamed_entries.len(),
                sync_report.versioned_entries.len(),
                sync_report.workspace_version,
            );
        }
        let ordered_packages: Vec<Package> =
            PublishRunner::resolve_publish_order(workspace_manifest.to_str().unwrap_or(CARGO_TOML))
                .await?;
        if ordered_packages.is_empty() {
            return Ok(Vec::new());
        }
        let mut results: Vec<PublishResult> = Vec::new();
        for package in ordered_packages {
            if !package.publish {
                log::info!("Skipping {} (publish = false)", package.name);
                continue;
            }
            log::info!("Publishing {} v{}...", package.name, package.version);
            let result: PublishResult = publish_package_with_retry(&package, max_retries).await;
            if result.success {
                if result.retries == 0 {
                    log::info!("Successfully published {}", result.package_name,);
                } else {
                    log::info!(
                        "Successfully published {} (retried {} times)",
                        result.package_name,
                        result.retries
                    );
                }
            } else {
                let err_msg: &str = result.error.as_deref().unwrap_or("");
                log::error!("Failed to publish {}: {err_msg}", result.package_name);
            }
            results.push(result);
        }
        Ok(results)
    }
}
