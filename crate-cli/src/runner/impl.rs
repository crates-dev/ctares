use super::*;

/// Static methods for [`CliRunner`].
impl CliRunner {
    /// Executes the parsed CLI command and returns a POSIX exit code (`0` on success, `1` on error).
    ///
    /// # Arguments
    ///
    /// - `&Args` - Parsed CLI arguments.
    ///
    /// # Returns
    ///
    /// - `i32` - Process exit code (`0` or `1`).
    pub async fn execute_cli(args: &Args) -> i32 {
        match args.get_command() {
            CommandType::Fmt => {
                if let Err(error) = WorkspaceFormatter::execute_fmt(args).await {
                    log::error!("fmt failed: {error}");
                    return 1;
                }
                0
            }
            CommandType::Bump => {
                let manifest_path: &str = args
                    .try_get_manifest_path()
                    .as_deref()
                    .unwrap_or(CARGO_TOML);
                let bump_type: &BumpVersionType = args
                    .try_get_bump_type()
                    .as_ref()
                    .unwrap_or(&BumpVersionType::Patch);
                match BumpRunner::execute_bump(manifest_path, bump_type).await {
                    Ok(result) => {
                        log::info!("bump: {result}");
                        0
                    }
                    Err(error) => {
                        log::error!("bump failed: {error}");
                        1
                    }
                }
            }
            CommandType::Publish => {
                let manifest_path: &str = args
                    .try_get_manifest_path()
                    .as_deref()
                    .unwrap_or(CARGO_TOML);
                let max_retries: u32 = args.get_max_retries();
                match PublishRunner::execute_publish(manifest_path, max_retries).await {
                    Ok(results) => {
                        let failed_count: usize = results
                            .iter()
                            .filter(|r: &&PublishResult| !r.get_success())
                            .count();
                        if failed_count > 0 {
                            log::error!("Publish completed with {failed_count} failures");
                            1
                        } else {
                            log::info!("All packages published successfully");
                            0
                        }
                    }
                    Err(error) => {
                        log::error!("publish failed: {error}");
                        1
                    }
                }
            }
            CommandType::Sync => {
                let manifest_path: &str = args
                    .try_get_manifest_path()
                    .as_deref()
                    .unwrap_or(CARGO_TOML);
                match SyncRunner::execute_sync(manifest_path).await {
                    Ok(report) => {
                        log::info!(
                            "sync complete: v{} (renamed {}, versioned {}, file_changed {})",
                            report.get_workspace_version(),
                            report.get_renamed_entries().len(),
                            report.get_versioned_entries().len(),
                            report.get_file_changed(),
                        );
                        0
                    }
                    Err(error) => {
                        log::error!("sync failed: {error}");
                        1
                    }
                }
            }
            CommandType::Coverage => {
                match CoverageRunner::execute_coverage(args.get_coverage()).await {
                    Ok(_) => {
                        log::info!("Coverage gate passed");
                        0
                    }
                    Err(error) => {
                        log::error!("coverage failed: {error}");
                        1
                    }
                }
            }
            CommandType::Help => {
                HelpPrinter::print_help();
                0
            }
            CommandType::Version => {
                VersionPrinter::print_version();
                0
            }
        }
    }
}
