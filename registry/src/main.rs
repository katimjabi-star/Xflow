use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use xvoice_registry::{Manifest, Router, export_tools};

#[derive(Parser)]
#[command(name = "xvoice-registry", version)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    Validate {
        #[arg(long)]
        manifest: PathBuf,
    },
    Route {
        #[arg(long)]
        manifest: PathBuf,
        #[arg(long)]
        text: String,
    },
    ExportTools {
        #[arg(long)]
        manifest: PathBuf,
    },
}

fn load_manifest(path: &Path) -> Result<Manifest, Vec<String>> {
    let raw = std::fs::read_to_string(path).map_err(|error| vec![format!("manifest: {error}")])?;
    Manifest::parse(&raw).map_err(|errors| errors.iter().map(|e| e.to_string()).collect())
}

fn report_errors(errors: &[String]) -> ExitCode {
    for error in errors {
        eprintln!("{error}");
    }
    ExitCode::FAILURE
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match cli.command {
        Command::Validate { manifest } => match load_manifest(&manifest) {
            Ok(_) => {
                println!("OK");
                ExitCode::SUCCESS
            }
            Err(errors) => {
                for error in errors {
                    println!("{error}");
                }
                ExitCode::FAILURE
            }
        },
        Command::Route { manifest, text } => match load_manifest(&manifest) {
            Ok(parsed) => {
                let router = Router::new(&parsed);
                match router.route(&text) {
                    Some(intent) => {
                        let confidence = (f64::from(intent.confidence) * 100.0).round() / 100.0;
                        println!(
                            "{}",
                            serde_json::json!({
                                "action": intent.action,
                                "slots": intent.slots,
                                "confidence": confidence
                            })
                        );
                    }
                    None => {
                        println!("{}", serde_json::json!({"action": null, "no_match": true}));
                    }
                }
                ExitCode::SUCCESS
            }
            Err(errors) => report_errors(&errors),
        },
        Command::ExportTools { manifest } => match load_manifest(&manifest) {
            Ok(parsed) => match serde_json::to_string_pretty(&export_tools(&parsed)) {
                Ok(rendered) => {
                    println!("{rendered}");
                    ExitCode::SUCCESS
                }
                Err(error) => report_errors(&[format!("manifest: {error}")]),
            },
            Err(errors) => report_errors(&errors),
        },
    }
}
