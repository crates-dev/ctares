use crate_cli::*;

use std::process::exit;

/// Run the requested subcommand and exit non-zero on failure.
#[tokio::main(flavor = "current_thread")]
async fn main() {
    Logger::init(log::LevelFilter::Info);
    let args: Args = Args::parse_args();
    let exit_code: i32 = CliRunner::execute_cli(&args).await;
    if exit_code != 0 {
        exit(exit_code);
    }
}
