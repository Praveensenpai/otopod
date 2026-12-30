mod cli;
mod domain;
mod infra;
mod tui;
mod ui;

use anyhow::Result;

const UPDATE: koushin::UpdateConfig = koushin::UpdateConfig::new(
    "Praveensenpai/otopod",
    "otopod",
    env!("CARGO_PKG_VERSION"),
    "OTOPOD_NO_UPDATE_CHECK",
)
.with_preferred_asset(koushin::PreferredAsset::linux_x86_64(
    "otopod-linux-x86_64.tar.gz",
));

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).is_some_and(|a| a == "update") {
        let yes = args.iter().skip(2).any(|a| a == "-y" || a == "--yes");
        koushin::run_update_cli(&UPDATE, yes).map_err(|e| anyhow::anyhow!(e))?;
        return Ok(());
    }
    let update_rx = koushin::spawn_background_check(&UPDATE);
    let res = cli::runner::run();
    koushin::report_if_ready(&UPDATE, update_rx);
    res
}
