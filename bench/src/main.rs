mod config;
mod encode;
mod lossless;
mod meta;
mod metrics;
mod run;
mod source;

use clap::Parser;
use std::path::PathBuf;

#[derive(Parser)]
enum Cmd {
    /// Encode, time and score everything in a bench.toml
    Run {
        config: PathBuf,
        #[arg(long, default_value = "out")]
        out: PathBuf,
        #[arg(long, default_value = "results")]
        results: PathBuf,
        /// encodes run concurrently (overrides [run].dispatch; 0 = as many as threads; must be <= threads). Each gets threads/dispatch. >1 = timings not clean
        #[arg(long)]
        dispatch: Option<usize>,
        /// ignore and delete previous results/out of the same run id instead of resuming
        #[arg(long)]
        fresh: bool,
    },
    /// Lossless sizes + timing + bit-exact round-trip check (ignores [sweep])
    Lossless {
        config: PathBuf,
        #[arg(long, default_value = "out")]
        out: PathBuf,
        #[arg(long, default_value = "results")]
        results: PathBuf,
    },
}

fn main() -> anyhow::Result<()> {
    match Cmd::parse() {
        Cmd::Run {
            config,
            out,
            results,
            dispatch,
            fresh,
        } => {
            let cfg: config::Config = toml::from_str(&std::fs::read_to_string(config)?)?;
            run::run(&cfg, &out, &results, dispatch, fresh)
        }
        Cmd::Lossless {
            config,
            out,
            results,
        } => {
            let cfg: config::Config = toml::from_str(&std::fs::read_to_string(config)?)?;
            lossless::run(&cfg, &out, &results)
        }
    }
}
