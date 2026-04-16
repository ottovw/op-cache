use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "op-cache")]
#[command(about = "A fast caching proxy for 1Password CLI op read commands")]
#[command(version)]
pub struct Cli {
    /// Path to the 1Password CLI binary
    #[arg(long, global = true, value_name = "PATH")]
    pub op_path: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// Read a secret (cached)
    Read {
        /// Secret reference (e.g., op://vault/item/field)
        reference: String,

        /// 1Password account to use (e.g., my.1password.com)
        #[arg(long)]
        account: Option<String>,
    },

    /// Check if the daemon is running
    Status,

    /// Show cache statistics
    Stats,

    /// Clear the cache
    Clear,

    /// Stop the daemon
    Stop,

    /// Run a command with op:// env vars resolved through the cache
    #[command(trailing_var_arg = true)]
    Run {
        /// 1Password account to use (e.g., my.1password.com)
        #[arg(long)]
        account: Option<String>,

        /// Command and arguments to execute
        #[arg(required = true, num_args = 1..)]
        command: Vec<String>,
    },

    /// Run the daemon in background
    #[command(hide = true)]
    Daemon,

    /// Run the daemon in foreground (for debugging)
    #[command(hide = true)]
    DaemonForeground,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_global_op_path_before_subcommand() {
        let cli = Cli::try_parse_from([
            "op-cache",
            "--op-path",
            "/custom/op",
            "read",
            "op://vault/item/field",
        ])
        .expect("cli should parse");

        assert_eq!(cli.op_path, Some(PathBuf::from("/custom/op")));

        match cli.command {
            Command::Read { reference, account } => {
                assert_eq!(reference, "op://vault/item/field");
                assert_eq!(account, None);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }

    #[test]
    fn parses_global_op_path_after_subcommand() {
        let cli = Cli::try_parse_from([
            "op-cache",
            "read",
            "op://vault/item/field",
            "--op-path",
            "/custom/op",
        ])
        .expect("cli should parse");

        assert_eq!(cli.op_path, Some(PathBuf::from("/custom/op")));

        match cli.command {
            Command::Read { reference, account } => {
                assert_eq!(reference, "op://vault/item/field");
                assert_eq!(account, None);
            }
            other => panic!("unexpected command: {other:?}"),
        }
    }
}
