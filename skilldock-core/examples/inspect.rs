//! Read-only live smoke check, no keyring or installation.
use skilldock_core::*;
#[tokio::main]
async fn main() -> Result<()> {
    let input = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "anthropics/skills".into());
    let job = Job::default();
    let repo = download(&Source::parse(&input, "", "")?, None, &job).await?;
    println!("{} · {} SKILL.md", repo.sha(), repo.folders().len());
    for f in repo.folders() {
        let p = repo.inspect(f, &job)?;
        println!(
            "{} · {} files · {} findings",
            p.metadata().name,
            p.files().len(),
            p.findings().len()
        );
    }
    Ok(())
}
