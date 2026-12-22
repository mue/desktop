use std::error::Error;

use semver::Version;
use serde::Deserialize;

pub const DOWNLOAD_URL: &str = "https://github.com/mue/desktop/releases/latest";
const API_URL: &str = "https://api.github.com/repos/mue/desktop/releases/latest";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
}

pub fn check() -> Result<Option<String>, Box<dyn Error>> {
    let release: Release = crate::photo::agent()
        .get(API_URL)
        .call()?
        .body_mut()
        .read_json()?;
    newer(&release.tag_name, env!("CARGO_PKG_VERSION"))
}

fn newer(tag: &str, current: &str) -> Result<Option<String>, Box<dyn Error>> {
    let latest = Version::parse(tag.trim_start_matches('v'))?;
    Ok((latest > Version::parse(current)?).then(|| latest.to_string()))
}

#[cfg(test)]
mod tests {
    use super::newer;

    #[test]
    fn only_newer_versions_count() {
        assert_eq!(newer("v0.10.0", "0.9.1").unwrap(), Some("0.10.0".into()));
        assert_eq!(newer("v0.9.1", "0.9.1").unwrap(), None);
        assert_eq!(newer("0.9.0", "0.9.1").unwrap(), None);
        assert!(newer("nightly", "0.9.1").is_err());
    }
}
