mod cli;
mod domain;
mod infra;
mod ui;

use anyhow::Result;

fn main() -> Result<()> {
    cli::runner::run()
}
