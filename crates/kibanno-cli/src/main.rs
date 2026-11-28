mod commands;

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(
    name = "kibanno",
    version,
    about = "Kibanno — Zero-legacy Phone, Tablet & Desktop native shell CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum BuildTarget {
    Desktop,
    Android,
    Ios,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Scaffold a clean, valid kibanno.json manifest (auto-detects Kongono projects).
    Init {
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        id: Option<String>,
        #[arg(long, default_value = "http://127.0.0.1:8080/")]
        url: String,
        #[arg(long)]
        force: bool,
    },
    /// Diagnose local native toolchains, manifest validity, asset vault integrity, and optional live server headers.
    Doctor {
        #[arg(long, default_value = "kibanno.json")]
        manifest: PathBuf,
        #[arg(long)]
        live: bool,
        #[arg(long)]
        json: bool,
    },
    /// Run automated security & UX proofs (origin pinning, zero-trust bridge ACLs, adaptive routing, vault SRI, live CSP).
    Prove {
        #[arg(long, default_value = "kibanno.json")]
        manifest: PathBuf,
        #[arg(long)]
        live: bool,
        #[arg(long)]
        json: bool,
    },
    /// Compute a SHA-384 SRI hash and ready-to-paste vault entry for a static asset.
    VaultHash {
        file: PathBuf,
        #[arg(long)]
        url_path: Option<String>,
        #[arg(long)]
        content_type: Option<String>,
    },
    /// Launch a Kibanno native shell in development mode against your manifest.
    Dev {
        #[arg(long, default_value = "kibanno.json")]
        manifest: PathBuf,
        #[arg(long, value_enum, default_value_t = BuildTarget::Desktop)]
        target: BuildTarget,
        #[arg(long)]
        shell_dir: Option<PathBuf>,
    },
    /// Build a verified release artifact for Desktop (Tauri v2), Android, or iOS.
    Build {
        #[arg(long, default_value = "kibanno.json")]
        manifest: PathBuf,
        #[arg(long, value_enum, default_value_t = BuildTarget::Desktop)]
        target: BuildTarget,
        #[arg(long)]
        shell_dir: Option<PathBuf>,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let result = match cli.command {
        Command::Init {
            dir,
            name,
            id,
            url,
            force,
        } => commands::cmd_init(&dir, name.as_deref(), id.as_deref(), &url, force),
        Command::Doctor {
            manifest,
            live,
            json,
        } => commands::cmd_doctor(&manifest, live, json),
        Command::Prove {
            manifest,
            live,
            json,
        } => commands::cmd_prove(&manifest, live, json),
        Command::VaultHash {
            file,
            url_path,
            content_type,
        } => commands::cmd_vault_hash(&file, url_path.as_deref(), content_type.as_deref()),
        Command::Dev {
            manifest,
            target,
            shell_dir,
        } => commands::cmd_dev(&manifest, target, shell_dir.as_deref()),
        Command::Build {
            manifest,
            target,
            shell_dir,
        } => commands::cmd_build(&manifest, target, shell_dir.as_deref()),
    };

    match result {
        Ok(code) => code,
        Err(msg) => {
            eprintln!("error: {msg}");
            ExitCode::FAILURE
        }
    }
}
