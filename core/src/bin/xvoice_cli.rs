use clap::Parser;
use serde_json::json;
use std::io::Write;
use std::path::PathBuf;
use std::time::Instant;
use xvoice_core::audio::AudioSource;
use xvoice_core::audio::file_source::FileSource;
use xvoice_core::engine::{Engine, EngineConfig, Tier};
use xvoice_core::events::{EngineEvent, ErrorCode};
use xvoice_core::stub;

#[derive(Parser)]
#[command(name = "xvoice-cli")]
struct Args {
    #[arg(long)]
    input: PathBuf,
    #[arg(long, default_value = "tiny")]
    tier: String,
    #[arg(long, default_value = "models")]
    model_dir: PathBuf,
    #[arg(long)]
    realtime: bool,
    #[arg(long)]
    stub: bool,
    #[arg(long)]
    float: bool,
    #[arg(long, default_value_t = 600)]
    hangover_ms: u64,
    #[arg(long)]
    no_postproc: bool,
    #[arg(long)]
    no_agc: bool,
}

fn emitter() -> impl FnMut(EngineEvent) + Send {
    let start = Instant::now();
    move |event: EngineEvent| {
        let mut value = serde_json::to_value(&event).unwrap();
        value["t_wall_ms"] = json!(start.elapsed().as_millis() as u64);
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        writeln!(out, "{value}").ok();
        out.flush().ok();
    }
}

fn main() {
    let args = Args::parse();
    if args.stub {
        let mut emit = emitter();
        stub::run(&args.input, args.realtime, &mut emit);
        return;
    }

    let mut emit = emitter();
    let tier = match Tier::parse(&args.tier) {
        Ok(tier) => tier,
        Err(message) => {
            emit(EngineEvent::Error {
                code: ErrorCode::ModelMissing,
                message,
                recoverable: false,
            });
            std::process::exit(2);
        }
    };
    let post = if args.no_postproc {
        xvoice_core::postproc::PostConfig {
            fillers: false,
            spoken_punctuation: false,
            inverse_text_normalization: false,
            capitalization: false,
            custom_vocabulary_enabled: false,
            custom_vocabulary: Vec::new(),
        }
    } else {
        xvoice_core::postproc::PostConfig::default()
    };
    let config = EngineConfig {
        model_dir: args.model_dir,
        tier,
        quantized: !args.float,
        hangover_ms: args.hangover_ms,
        post,
        auto_gain: !args.no_agc,
        ..EngineConfig::default()
    };

    let mut engine = match Engine::create(config, Box::new(emitter())) {
        Ok(engine) => engine,
        Err((code, message)) => {
            emit(EngineEvent::Error {
                code,
                message,
                recoverable: false,
            });
            std::process::exit(2);
        }
    };

    let mut source = FileSource::new(args.input, args.realtime);
    let frames = source.frames();
    if let Err(message) = source.start() {
        engine.emit_error(ErrorCode::AudioDeviceLost, message, true);
        return;
    }
    if let Err((code, message)) = engine.run_stream(frames) {
        engine.emit_error(code, message, false);
        source.stop();
        std::process::exit(2);
    }
    source.stop();
}
