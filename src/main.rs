use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use exiled_forge::{
    read_png_dimensions, run_desktop, run_headless_smoke, run_render_smoke, validate_assets,
};

enum CliCommand {
    Desktop,
    Help,
    ValidateAssets { assets_dir: PathBuf },
    HeadlessSmoke { ticks: u32, assets_dir: PathBuf },
    RenderSmoke { output_path: PathBuf },
}

fn usage() -> &'static str {
    "Usage: exiled-forge [OPTIONS]\n\
     \n\
     Options:\n\
       --validate-assets [--assets-dir <DIR>]          Validate RON data and sprite sheets\n\
       --headless-smoke --ticks <N> [--assets-dir DIR] Run deterministic 60 Hz headless smoke test\n\
       --render-smoke <OUT.PNG>                        Render 480x270 scene to PNG and exit\n\
       -h, --help                                      Show this help message"
}

fn parse_args(args: impl Iterator<Item = String>) -> Result<CliCommand, String> {
    let mut items: Vec<String> = args.collect();
    if items.is_empty() {
        return Ok(CliCommand::Desktop);
    }

    let first = items.remove(0);
    match first.as_str() {
        "-h" | "--help" => {
            if items.is_empty() {
                Ok(CliCommand::Help)
            } else {
                Err(format!("unexpected argument after {first}: {}", items[0]))
            }
        }
        "--validate-assets" => {
            let mut assets_dir = PathBuf::from("assets");
            let mut idx = 0;
            while idx < items.len() {
                if items[idx] == "--assets-dir" {
                    let val = items
                        .get(idx + 1)
                        .ok_or_else(|| "missing value for --assets-dir".to_owned())?;
                    assets_dir = PathBuf::from(val);
                    idx += 2;
                } else if let Some(val) = items[idx].strip_prefix("--assets-dir=") {
                    assets_dir = PathBuf::from(val);
                    idx += 1;
                } else {
                    return Err(format!("unknown argument: {}", items[idx]));
                }
            }
            Ok(CliCommand::ValidateAssets { assets_dir })
        }
        "--headless-smoke" => {
            let mut ticks: Option<u32> = None;
            let mut assets_dir = PathBuf::from("assets");
            let mut idx = 0;
            while idx < items.len() {
                if items[idx] == "--ticks" {
                    let raw = items
                        .get(idx + 1)
                        .ok_or_else(|| "missing value for --ticks".to_owned())?;
                    let parsed = raw
                        .parse::<u32>()
                        .map_err(|_| format!("invalid --ticks value: {raw}"))?;
                    ticks = Some(parsed);
                    idx += 2;
                } else if let Some(raw) = items[idx].strip_prefix("--ticks=") {
                    let parsed = raw
                        .parse::<u32>()
                        .map_err(|_| format!("invalid --ticks value: {raw}"))?;
                    ticks = Some(parsed);
                    idx += 1;
                } else if items[idx] == "--assets-dir" {
                    let val = items
                        .get(idx + 1)
                        .ok_or_else(|| "missing value for --assets-dir".to_owned())?;
                    assets_dir = PathBuf::from(val);
                    idx += 2;
                } else if let Some(val) = items[idx].strip_prefix("--assets-dir=") {
                    assets_dir = PathBuf::from(val);
                    idx += 1;
                } else {
                    return Err(format!("unknown argument: {}", items[idx]));
                }
            }
            let ticks = ticks.ok_or_else(|| "--headless-smoke requires --ticks <N>".to_owned())?;
            if ticks == 0 {
                return Err("--ticks must be greater than 0".to_owned());
            }
            Ok(CliCommand::HeadlessSmoke { ticks, assets_dir })
        }
        "--render-smoke" => {
            let output_path = items
                .first()
                .ok_or_else(|| "--render-smoke requires <OUT.PNG>".to_owned())?;
            if items.len() > 1 {
                return Err(format!("unexpected extra argument: {}", items[1]));
            }
            Ok(CliCommand::RenderSmoke {
                output_path: PathBuf::from(output_path),
            })
        }
        other => Err(format!("unknown option: {other}")),
    }
}

fn main() -> ExitCode {
    let command = match parse_args(env::args().skip(1)) {
        Ok(cmd) => cmd,
        Err(err) => {
            eprintln!("error: {err}\n\n{}", usage());
            return ExitCode::from(2);
        }
    };

    match command {
        CliCommand::Help => {
            println!("{}", usage());
            ExitCode::SUCCESS
        }
        CliCommand::Desktop => {
            if run_desktop().is_success() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        CliCommand::ValidateAssets { assets_dir } => match validate_assets(&assets_dir) {
            Ok(report) => {
                println!(
                    "OK: validated {} items, {} enemies, {} sprites in {}",
                    report.items,
                    report.enemies,
                    report.sprites,
                    assets_dir.display()
                );
                ExitCode::SUCCESS
            }
            Err(err) => {
                eprintln!("error: {err}");
                ExitCode::FAILURE
            }
        },
        CliCommand::HeadlessSmoke { ticks, assets_dir } => {
            match run_headless_smoke(ticks, &assets_dir) {
                Ok(report) => {
                    println!("{}", report.to_json());
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::FAILURE
                }
            }
        }
        CliCommand::RenderSmoke { output_path } => {
            if let Some(parent) = output_path.parent()
                && !parent.as_os_str().is_empty()
                && let Err(err) = fs::create_dir_all(parent)
            {
                eprintln!("error: failed to create output directory: {err}");
                return ExitCode::FAILURE;
            }
            let _ = fs::remove_file(&output_path);

            let exit = run_render_smoke(output_path.clone());
            if !exit.is_success() {
                return ExitCode::FAILURE;
            }

            match read_png_dimensions(&output_path) {
                Ok((w, h)) => {
                    println!(
                        "OK: rendered smoke screenshot to {} ({w}x{h})",
                        output_path.display()
                    );
                    ExitCode::SUCCESS
                }
                Err(err) => {
                    eprintln!("error: {err}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
