use clap::Parser;
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;
use xvoice_core::{events::EngineEvent, stub};

#[derive(Parser)]
#[command(name = "xvoice-cli")]
struct Args {
    #[arg(long)]
    input: PathBuf,
    #[arg(long, default_value = "tiny")]
    tier: String,
    #[arg(long)]
    model_dir: Option<PathBuf>,
    #[arg(long)]
    realtime: bool,
    #[arg(long)]
    stub: bool,
}

fn main() {
    let args = Args::parse();
    let start = Instant::now();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    let mut emit = |event: EngineEvent| {
        let mut value = serde_json::to_value(&event).unwrap();
        value["t_wall_ms"] = json!(start.elapsed().as_millis() as u64);
        writeln!(out, "{}", value).ok();
        out.flush().ok();
    };
    if args.stub {
        stub::run(&args.input, args.realtime, &mut emit);
    } else {
        emit(EngineEvent::Error {
            code: xvoice_core::events::ErrorCode::ModelMissing,
            message: "real engine lands in phase 1; run with --stub".into(),
            recoverable: false,
        });
        std::process::exit(3);
    }
}
