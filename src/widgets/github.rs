//! Public repository information is a read-only request to api.github.com.
//! A person can instead choose GitHub CLI. gh owns its credentials. We keep
//! only the view model in memory, never its raw responses or private URLs.
use chrono::{DateTime, Local, NaiveDate};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub enabled: bool,
    pub show_chart: bool,
    pub repository: Option<Repository>,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            enabled: false,
            show_chart: true,
            repository: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Repository {
    pub name: String,
    #[serde(default)]
    pub cli: bool,
}

pub fn valid(value: &Value) -> bool {
    value.is_null()
        || serde_json::from_value::<Repository>(value.clone())
            .is_ok_and(|r| Repository::new(&r.name, r.cli).as_ref() == Ok(&r))
}

impl Repository {
    pub fn new(input: &str, cli: bool) -> Result<Self, &'static str> {
        let input = input.trim();
        let name = input
            .strip_prefix("https://github.com/")
            .unwrap_or(input)
            .trim_end_matches('/');
        let name = name.strip_suffix(".git").unwrap_or(name);
        let error = "Enter owner/repository or its github.com address.";
        let (owner, repo) = name.split_once('/').ok_or(error)?;
        if owner.is_empty()
            || owner.len() > 39
            || !owner
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            || owner.starts_with('-')
            || owner.ends_with('-')
            || repo.is_empty()
            || repo.len() > 100
            || matches!(repo, "." | "..")
            || !repo
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b))
        {
            return Err(error);
        }
        Ok(Self {
            name: name.into(),
            cli,
        })
    }
    pub fn url(&self, page: &str) -> String {
        format!("https://github.com/{}{page}", self.name)
    }
}

pub const DAYS: usize = 42;

#[derive(Clone)]
pub struct Pull {
    pub number: u64,
    pub title: String,
    pub draft: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Build {
    Passed,
    Failed,
    Running,
    Cancelled,
    Other,
}

impl Build {
    pub fn label(self) -> &'static str {
        match self {
            Self::Passed => "Passed",
            Self::Failed => "Failed",
            Self::Running => "Running",
            Self::Cancelled => "Cancelled",
            Self::Other => "Completed",
        }
    }
}

#[derive(Clone)]
pub struct Run {
    pub id: u64,
    pub name: String,
    pub status: Build,
}
#[derive(Clone)]
pub struct Activity {
    pub days: [u16; DAYS],
    pub personal: bool,
    pub truncated: bool,
}

#[derive(Clone)]
pub struct Snapshot {
    pub pulls: Vec<Pull>,
    pub run: Option<Run>,
    pub chart: Option<Activity>,
    pub checked: DateTime<Local>,
    pub warning: Option<&'static str>,
}

const INVALID: &str = "GitHub returned an unexpected response.";
const UNREACHABLE: &str = "Can't reach GitHub. Check your connection.";
const UNAVAILABLE: &str = "Check the repository name or use GitHub CLI for private access.";
const AUTH: &str = "Check GitHub CLI sign-in and repository access.";
const LIMITED: &str = "GitHub rate limit reached. Retrying automatically.";
const LIMIT: usize = 2 * 1024 * 1024;

/// A successful pull request list can share a rate limit with a failed
/// calendar or workflow request. Back off the whole feed in either case.
pub fn retry_after(result: &Result<Snapshot, &'static str>) -> Duration {
    let limited = match result {
        Err(message) => *message == LIMITED,
        Ok(snapshot) => snapshot.warning == Some(LIMITED),
    };
    Duration::from_secs(if limited { 3600 } else { 900 })
}

fn clean(s: &str) -> String {
    s.chars().filter(|c| !c.is_control()).take(128).collect()
}

fn pulls(value: &Value) -> Result<Vec<Pull>, &'static str> {
    value
        .as_array()
        .ok_or(INVALID)?
        .iter()
        .take(21)
        .map(|p| {
            Ok(Pull {
                number: p["number"].as_u64().ok_or(INVALID)?,
                title: clean(p["title"].as_str().ok_or(INVALID)?),
                draft: p["draft"].as_bool().unwrap_or(false),
            })
        })
        .collect()
}

fn workflow(value: &Value) -> Result<Option<Run>, &'static str> {
    let Some(latest) = value["workflow_runs"].as_array().ok_or(INVALID)?.first() else {
        return Ok(None);
    };
    let status = match latest["conclusion"].as_str() {
        Some("success") => Build::Passed,
        Some("failure" | "timed_out" | "startup_failure" | "action_required") => Build::Failed,
        Some("cancelled" | "stale") => Build::Cancelled,
        None if latest["status"] != "completed" => Build::Running,
        _ => Build::Other,
    };
    Ok(Some(Run {
        id: latest["id"].as_u64().ok_or(INVALID)?,
        name: clean(latest["name"].as_str().unwrap_or("Actions")),
        status,
    }))
}

fn graph(value: &Value, personal: bool, today: NaiveDate) -> Result<Activity, &'static str> {
    let mut days = [0u16; DAYS];
    let mut add = |date: NaiveDate, n: u64| {
        let age = (today - date).num_days();
        if (0..DAYS as i64).contains(&age) {
            let slot = &mut days[DAYS - 1 - age as usize];
            *slot = slot.saturating_add(n.min(u16::MAX as u64) as u16);
        }
    };
    let mut truncated = false;
    if personal {
        let weeks = value
            .pointer("/data/viewer/contributionsCollection/contributionCalendar/weeks")
            .and_then(Value::as_array)
            .ok_or(INVALID)?;
        for week in weeks {
            for day in week["contributionDays"].as_array().ok_or(INVALID)? {
                let date = day["date"]
                    .as_str()
                    .ok_or(INVALID)?
                    .parse()
                    .map_err(|_| INVALID)?;
                add(date, day["contributionCount"].as_u64().ok_or(INVALID)?);
            }
        }
    } else {
        let commits = value.as_array().ok_or(INVALID)?;
        truncated = commits.len() >= 100;
        for commit in commits {
            let date = commit
                .pointer("/commit/committer/date")
                .and_then(Value::as_str)
                .and_then(|d| DateTime::parse_from_rfc3339(d).ok())
                .ok_or(INVALID)?;
            add(date.with_timezone(&Local).date_naive(), 1);
        }
    }
    Ok(Activity {
        days,
        personal,
        truncated,
    })
}

fn cli_json(success: bool, bytes: &[u8]) -> Result<Value, &'static str> {
    let json: Value =
        serde_json::from_slice(bytes).map_err(|_| if success { INVALID } else { AUTH })?;
    let limited = |error: &Value| {
        error["type"] == "RATE_LIMITED"
            || error["status"] == "429"
            || error["status"] == 429
            || error["message"]
                .as_str()
                .is_some_and(|m| m.to_ascii_lowercase().contains("rate limit"))
    };
    let errors = json["errors"].as_array();
    if limited(&json) || errors.is_some_and(|errors| errors.iter().any(limited)) {
        return Err(LIMITED);
    }
    if !success || errors.is_some_and(|errors| !errors.is_empty()) {
        return Err(AUTH);
    }
    Ok(json)
}

async fn gh(args: &[&str]) -> Result<Value, &'static str> {
    let (success, bytes) = super::bounded_output("gh", args, LIMIT, 14)
        .await
        .map_err(|_| AUTH)?;
    cli_json(success, &bytes)
}

async fn request(
    client: &reqwest::Client,
    repo: &Repository,
    path: &str,
) -> Result<Value, &'static str> {
    let endpoint = format!("repos/{}/{path}", repo.name);
    if repo.cli {
        return gh(&["api", "--hostname", "github.com", &endpoint]).await;
    }
    let mut response = client
        .get(format!("https://api.github.com/{endpoint}"))
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|_| UNREACHABLE)?;
    match response.status().as_u16() {
        200 => (),
        429 => return Err(LIMITED),
        403 if response.headers().contains_key("retry-after")
            || response
                .headers()
                .get("x-ratelimit-remaining")
                .is_some_and(|v| v == "0") =>
        {
            return Err(LIMITED);
        }
        301 | 302 | 401 | 403 | 404 => return Err(UNAVAILABLE),
        _ => return Err(UNREACHABLE),
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| UNREACHABLE)? {
        if bytes.len() + chunk.len() > LIMIT {
            return Err("GitHub response too large.");
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes).map_err(|_| INVALID)
}

pub async fn fetch(repo: &Repository, show_chart: bool) -> Result<Snapshot, &'static str> {
    // Recheck saved input too. Form validation is not a trust boundary.
    if &Repository::new(&repo.name, repo.cli)? != repo {
        return Err(UNAVAILABLE);
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(14))
        .user_agent(concat!("Halcyon/", env!("CARGO_PKG_VERSION")))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| UNREACHABLE)?;
    let today = Local::now().date_naive();
    let date = today - chrono::Duration::days(DAYS as i64);
    let activity = async {
        if !show_chart {
            return Ok(None);
        }
        let json = if repo.cli {
            // The viewer's contribution calendar, not a count of repo commits.
            let query = format!(
                "query=query {{ viewer {{ contributionsCollection(from: \"{date}T00:00:00Z\") {{ contributionCalendar {{ weeks {{ contributionDays {{ date contributionCount }} }} }} }} }} }}"
            );
            gh(&["api", "--hostname", "github.com", "graphql", "-f", &query]).await?
        } else {
            request(
                &client,
                repo,
                &format!("commits?per_page=100&since={date}T00:00:00Z"),
            )
            .await?
        };
        graph(&json, repo.cli, today).map(Some)
    };
    let (prs, runs, chart) = tokio::join!(
        request(
            &client,
            repo,
            "pulls?state=open&sort=updated&direction=desc&per_page=21"
        ),
        request(&client, repo, "actions/runs?per_page=1"),
        activity
    );
    let run = runs.and_then(|json| workflow(&json));
    let errors = [run.as_ref().err().copied(), chart.as_ref().err().copied()];
    let warning = if errors.contains(&Some(LIMITED)) {
        Some(LIMITED)
    } else {
        errors.into_iter().flatten().next()
    };
    let pulls = prs.and_then(|json| pulls(&json)).map_err(|reason| {
        if warning == Some(LIMITED) {
            LIMITED
        } else {
            reason
        }
    })?;
    Ok(Snapshot {
        pulls,
        run: run.ok().flatten(),
        chart: chart.ok().flatten(),
        checked: Local::now(),
        warning,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn github_rate_limits_back_off_without_displaying_an_api_error_or_confusing_it_with_access() {
        for (success, body) in [
            (
                false,
                r#"{"message":"API rate limit exceeded for a private address"}"#,
            ),
            (false, r#"{"message":"secondary rate limit"}"#),
            (false, r#"{"status":"429"}"#),
            (
                true,
                r#"{"errors":[{"type":"RATE_LIMITED","message":"account information"}]}"#,
            ),
        ] {
            let reason = cli_json(success, body.as_bytes()).unwrap_err();
            assert_eq!(reason, LIMITED);
            assert_eq!(retry_after(&Err(reason)).as_secs(), 3600);
        }
        let snapshot = Snapshot {
            pulls: vec![],
            run: None,
            chart: None,
            checked: Local::now(),
            warning: Some(LIMITED),
        };
        assert_eq!(retry_after(&Ok(snapshot)).as_secs(), 3600);
        assert_eq!(retry_after(&Err(AUTH)).as_secs(), 900);
        assert_eq!(
            cli_json(false, br#"{"message":"No access to private data"}"#).unwrap_err(),
            AUTH
        );
        assert_eq!(cli_json(false, b"").unwrap_err(), AUTH);
        assert_eq!(cli_json(true, b"[]").unwrap(), serde_json::json!([]));
    }
    #[test]
    fn github_only_accepts_one_repository_on_the_fixed_host() {
        for invalid in [
            "--help/a",
            "https://elsewhere/repo",
            "me/..",
            "me/r?q=secret",
            "me/name/actions",
            "test/%2f",
            "me/r#tag",
        ] {
            assert!(Repository::new(invalid, false).is_err(), "{invalid}");
        }
        assert_eq!(
            Repository::new("https://github.com/me/a.b.git/", false)
                .unwrap()
                .name,
            "me/a.b"
        );
    }
    #[test]
    fn github_separates_public_commits_from_personal_contributions_and_run_state() {
        let day = NaiveDate::from_ymd_opt(2026, 11, 10).unwrap();
        let calendar = serde_json::json!({"data":{"viewer":{"contributionsCollection":{"contributionCalendar":{"weeks":[{"contributionDays":[{"date":"2026-11-10","contributionCount":7}]}]}}}}});
        assert_eq!(graph(&calendar, true, day).unwrap().days[DAYS - 1], 7);
        assert!(graph(&calendar, false, day).is_err());
        let json = serde_json::json!({"workflow_runs":[{"id":9,"status":"completed","conclusion":"timed_out","name":"CI"}]});
        assert_eq!(workflow(&json).unwrap().unwrap().status, Build::Failed);
        assert!(
            workflow(&serde_json::json!({"workflow_runs":[]}))
                .unwrap()
                .is_none()
        );
    }
}
