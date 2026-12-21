//! Explicitly scoped, read-only GitHub issue access. Tokens stay in the vault.
use super::*;
use futures_util::StreamExt;

fn repository(raw: &str) -> Result<String> {
    let parts: Vec<_> = raw.split('/').collect();
    ensure!(
        parts.len() == 2
            && parts.iter().all(|p| !p.is_empty()
                && p.len() <= 100
                && *p != "."
                && *p != ".."
                && p.bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c))),
        "Enter an owner/repository name"
    );
    Ok(raw.to_ascii_lowercase())
}
fn grants(s: &Store) -> Result<Vec<String>> {
    s.setting("asuras.github.repositories")?
        .map(|raw| serde_json::from_str(&raw))
        .transpose()
        .map(|x| x.unwrap_or_default())
        .map_err(Into::into)
}
pub(super) async fn dispatch(root: &PortableRoot, v: &Value, op: &str) -> Result<Value> {
    let s = Store::open(root)?;
    let mut repos = grants(&s)?;
    if op == "github.status" {
        return Ok(json!({"repositories":repos,"scope":"read issues","credential_label":"github"}));
    }
    let repo = repository(field(v, "repository", 201)?)?;
    ensure!(v["confirm"] == true, "Confirm this GitHub action");
    if op == "github.authorize" || op == "github.revoke" {
        if op == "github.authorize" {
            let _token = vault::secret(root, "github")?;
            if !repos.contains(&repo) {
                ensure!(repos.len() < 32, "Too many repositories");
                repos.push(repo.clone());
            }
        } else {
            repos.retain(|r| r != &repo);
        }
        s.set_setting(
            "asuras.github.repositories",
            &serde_json::to_string(&repos)?,
        )?;
        event(&s, None, None, op, json!({"repository":repo}))?;
        return Ok(json!({"repositories":repos}));
    }
    ensure!(op == "github.issues", "Unknown GitHub operation");
    ensure!(
        s.setting("asuras.network")?.as_deref() == Some("true"),
        "Enable online Asuras tools first"
    );
    ensure!(repos.contains(&repo), "Repository is not authorized");
    let page = v["page"].as_u64().unwrap_or(1);
    ensure!((1..=10).contains(&page), "Page must be between 1 and 10");
    let token = vault::secret(root, "github")?;
    drop(s);
    let client = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(20))
        .user_agent("Vijaya-Asuras")
        .build()?;
    let response = client
        .get(format!("https://api.github.com/repos/{repo}/issues"))
        .header("Accept", "application/vnd.github+json")
        .header("X-GitHub-Api-Version", "2022-11-28")
        .bearer_auth(token.as_str())
        .query(&[
            ("state", "open".to_owned()),
            ("per_page", "30".into()),
            ("page", page.to_string()),
        ])
        .send()
        .await?;
    let status = response.status();
    ensure!(
        status.is_success(),
        "GitHub returned HTTP {status}; check access or rate limits"
    );
    let mut stream = response.bytes_stream();
    let mut data = Vec::new();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        ensure!(
            data.len() + chunk.len() <= 1024 * 1024,
            "GitHub response exceeds limit"
        );
        data.extend_from_slice(&chunk);
    }
    let raw: Vec<Value> = serde_json::from_slice(&data)?;
    ensure!(raw.len() <= 30, "Unexpected GitHub response");
    let issues:Vec<Value>=raw.into_iter().filter(|x|x.get("pull_request").is_none()).map(|x|json!({
        "number":x["number"],"title":x["title"],"state":x["state"],"url":x["html_url"],
        "updated_at":x["updated_at"],"body":x["body"].as_str().unwrap_or("").chars().take(16000).collect::<String>()
    })).collect();
    let s = Store::open(root)?;
    event(
        &s,
        None,
        None,
        "github.issues_read",
        json!({"repository":repo,"count":issues.len()}),
    )?;
    Ok(json!({"repository":repo,"page":page,"issues":issues,"untrusted":true}))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn repository_names_cannot_change_the_destination() {
        assert_eq!(repository("Owner/Repo").unwrap(), "owner/repo");
        for r in [
            "../repo",
            "owner/..",
            "owner/repo?x",
            "https://evil.test/x",
            "owner/repo/extra",
            "owner/%2f",
        ] {
            assert!(repository(r).is_err(), "{r}");
        }
    }
}
