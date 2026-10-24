use std::env;

use serde::{Deserialize, Serialize};
use tracing::{info, info_span};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HivePermission {
    pub id: String,
    pub scope: Option<String>,
}

pub struct HiveConfig {
    pub url: String,
    pub secret: String,
}

impl HiveConfig {
    pub fn init() -> Result<Self, anyhow::Error> {
        let _span = info_span!("hive_config").entered();

        let url =
            env::var("HIVE_URL").unwrap_or(String::from("https://hive.datasektionen.se/api/v1"));
        info!(url = url);

        Ok(Self {
            url,
            secret: env::var("HIVE_SECRET")?,
        })
    }
}

pub struct HiveClient {
    client: reqwest::Client,
    url: String,
    secret: String,
}

impl HiveClient {
    pub fn new(config: HiveConfig) -> Self {
        Self {
            client: reqwest::Client::new(),
            url: config.url,
            secret: config.secret,
        }
    }

    fn url(&self, token: &str, perm: &'static str) -> String {
        format!("{}/token/{}/permission/{}", self.url, token, perm)
    }

    pub async fn check_perm(&self, token: &str, perm: &'static str) -> Result<bool, anyhow::Error> {
        let response = self
            .client
            .get(self.url(token, perm))
            .bearer_auth(&self.secret)
            .send()
            .await?
            .error_for_status()?
            .text()
            .await?;

        let result = response.trim().parse::<bool>()?;

        Ok(result)
    }
}
