mod inference;
mod ui_benchmark;

use std::path::PathBuf;

use clap::{Parser, Subcommand, ValueEnum};

#[derive(Debug, Parser)]
#[command(name = "gzre-bench", about = "Milestone 0.1 benchmark harness")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    Hardware {
        #[arg(long, default_value = "docs/evidence/hardware.json")]
        output: PathBuf,
    },
    Ui {
        #[arg(value_enum)]
        framework: UiFramework,
        #[arg(long, default_value_t = 5.0)]
        seconds: f32,
        #[arg(long)]
        reduced_motion: bool,
        #[arg(long)]
        output: PathBuf,
    },
    Inference {
        #[arg(value_enum)]
        mode: InferenceMode,
        #[arg(long)]
        model: PathBuf,
        #[arg(long, default_value_t = 3)]
        iterations: usize,
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum UiFramework {
    Egui,
    Iced,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum InferenceMode {
    LlamaCli,
    LlamaServer,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();
    match cli.command {
        Command::Hardware { output } => ui_benchmark::write_hardware_report(&output)?,
        Command::Ui {
            framework,
            seconds,
            reduced_motion,
            output,
        } => match framework {
            UiFramework::Egui => ui_benchmark::run_egui(seconds, reduced_motion, output)?,
            UiFramework::Iced => ui_benchmark::run_iced(seconds, reduced_motion, output)?,
        },
        Command::Inference {
            mode,
            model,
            iterations,
            output,
        } => inference::run(mode, model, iterations, output)?,
    }
    Ok(())
}
