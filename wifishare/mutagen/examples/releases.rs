//! Lists the Mutagen releases available for this computer (a quick check that downloads work from here).
fn main() -> anyhow::Result<()> {
    for r in mutagen_gui_core::install::fetch_releases()?.iter().take(5) {
        println!("{:12} prerelease={:5} asset={}", r.version, r.prerelease, r.asset.as_ref().map(|a| a.name.as_str()).unwrap_or("-"));
    }
    Ok(())
}
