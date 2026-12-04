use std::path::Path;

use reqwest::cookie::Jar;

/// Session cookies for an account on community.bistudio.com, read from
/// `.community_details.yaml` (git-ignored).
#[derive(serde::Deserialize)]
pub struct CommunityDetails {
    session: String,
    token: String,
    user_id: String,
    user_name: String,
    shopify: String,
}

impl std::fmt::Debug for CommunityDetails {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Never print the session secrets.
        f.debug_struct("CommunityDetails")
            .field("user_name", &self.user_name)
            .finish_non_exhaustive()
    }
}

impl CommunityDetails {
    /// Load from `.community_details.yaml` in the current directory.
    ///
    /// # Errors
    /// If the file is missing or malformed.
    pub fn load() -> crate::Result<Self> {
        Self::load_from(Path::new(".community_details.yaml"))
    }

    /// # Errors
    /// If the file is missing or malformed.
    pub fn load_from(path: &Path) -> crate::Result<Self> {
        let content = fs_err::read_to_string(path).map_err(|e| e.to_string())?;
        serde_yaml::from_str(&content).map_err(|e| format!("{}: {e}", path.display()))
    }

    #[must_use]
    pub fn user_name(&self) -> &str {
        &self.user_name
    }

    pub(crate) fn to_cookies(&self) -> Jar {
        let jar = Jar::default();
        let url = "https://community.bistudio.com/"
            .parse()
            .expect("static url is valid");
        jar.add_cookie_str(&format!("community_session={}", self.session), &url);
        jar.add_cookie_str(&format!("communityToken={}", self.token), &url);
        jar.add_cookie_str(&format!("communityUserID={}", self.user_id), &url);
        jar.add_cookie_str(&format!("communityUserName={}", self.user_name), &url);
        jar.add_cookie_str(&format!("_shopify_y={}", self.shopify), &url);
        jar
    }
}
