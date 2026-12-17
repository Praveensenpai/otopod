mod cli;
mod domain;
mod infra;
mod tui;
mod ui;

use anyhow::Result;

fn main() -> Result<()> {
    cli::runner::run()
}
