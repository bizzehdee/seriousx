//! The base URLs of the services that sign-in calls.

use std::net::IpAddr;

use reqwest::Url;

const MICROSOFT_LOGIN: &str = "https://login.microsoftonline.com";

/// The base URL of each sign-in service.
///
/// Production values are fixed here. A test replaces one with the address
/// of a local server.
#[derive(Debug, Clone)]
pub struct Endpoints {
    microsoft_login: Url,
}

/// A replacement base URL was rejected.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("a service URL must be an https URL, or an http URL on a loopback address")]
pub struct InvalidEndpoint;

impl Endpoints {
    /// Returns the production endpoints.
    pub fn production() -> Self {
        Self {
            microsoft_login: Url::parse(MICROSOFT_LOGIN)
                .expect("the production URL constant is a valid URL"),
        }
    }

    /// Replaces the base URL of the Microsoft sign-in service.
    pub fn with_microsoft_login(mut self, base_url: &str) -> Result<Self, InvalidEndpoint> {
        self.microsoft_login = checked(base_url)?;
        Ok(self)
    }

    pub(crate) fn microsoft_login(&self, path: &str) -> Url {
        let mut url = self.microsoft_login.clone();
        url.set_path(path);
        url
    }
}

/// Plain `http` is accepted for a loopback host only, so that a token can
/// never be sent unencrypted to another machine.
fn checked(base_url: &str) -> Result<Url, InvalidEndpoint> {
    let url = Url::parse(base_url).map_err(|_| InvalidEndpoint)?;
    let host = url.host_str().unwrap_or_default();
    let loopback = host == "localhost"
        || host
            .trim_matches(['[', ']'])
            .parse::<IpAddr>()
            .is_ok_and(|address| address.is_loopback());
    match url.scheme() {
        "https" => Ok(url),
        "http" if loopback => Ok(url),
        _ => Err(InvalidEndpoint),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_https_and_loopback_http() {
        for base_url in [
            "https://login.example.test",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
            "http://localhost:8080",
        ] {
            assert!(
                Endpoints::production()
                    .with_microsoft_login(base_url)
                    .is_ok(),
                "{base_url}"
            );
        }
    }

    #[test]
    fn rejects_plain_http_on_another_host_and_non_urls() {
        for base_url in ["http://login.example.test", "ftp://127.0.0.1", "not a url"] {
            assert_eq!(
                Endpoints::production()
                    .with_microsoft_login(base_url)
                    .unwrap_err(),
                InvalidEndpoint,
                "{base_url}"
            );
        }
    }

    #[test]
    fn joins_a_path_to_the_base_url() {
        let url = Endpoints::production().microsoft_login("/consumers/oauth2/v2.0/token");

        assert_eq!(
            url.as_str(),
            "https://login.microsoftonline.com/consumers/oauth2/v2.0/token"
        );
    }
}
