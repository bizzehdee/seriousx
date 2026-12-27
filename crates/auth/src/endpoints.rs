//! The base URLs of the services that sign-in calls.

use std::net::IpAddr;

use reqwest::Url;

use crate::error::Service;

const MICROSOFT_LOGIN: &str = "https://login.microsoftonline.com";
const MICROSOFT_LIVE: &str = "https://login.live.com";
const XBOX_USER_AUTH: &str = "https://user.auth.xboxlive.com";
const XBOX_XSTS: &str = "https://xsts.auth.xboxlive.com";
const XHOME_STREAMING: &str = "https://xhome.gssv-play-prod.xboxlive.com";
const XCLOUD_STREAMING: &str = "https://xgpuweb.gssv-play-prod.xboxlive.com";
const XCLOUD_FREE_STREAMING: &str = "https://xgpuwebf2p.gssv-play-prod.xboxlive.com";
const XBOX_TITLE_HUB: &str = "https://titlehub.xboxlive.com";
const XBOX_CONSOLE_COMMANDS: &str = "https://xccs.xboxlive.com";
const XBOX_STORE_IMAGES: &str = "https://store-images.s-microsoft.com";
const MICROSOFT_STORE_CATALOG: &str = "https://displaycatalog.mp.microsoft.com";
const GAME_PASS_CATALOG: &str = "https://catalog.gamepass.com";
const XBOX_ACHIEVEMENTS: &str = "https://achievements.xboxlive.com";
const XBOX_USER_STATS: &str = "https://userstats.xboxlive.com";
const XBOX_LIVE_IMAGES: &str = "https://images-eds-ssl.xboxlive.com";
const XBOX_PEOPLE_HUB: &str = "https://peoplehub.xboxlive.com";
const XBOX_MEDIA_HUB: &str = "https://mediahub.xboxlive.com";
const XBOX_COLLECTIONS: &str = "https://collections.mp.microsoft.com";
const GITHUB: &str = "https://api.github.com";

/// The base URL of each sign-in service.
///
/// Production values are fixed here. A test replaces one with the address
/// of a local server.
#[derive(Debug, Clone)]
pub struct Endpoints {
    microsoft_login: Url,
    microsoft_live: Url,
    xbox_user_auth: Url,
    xbox_xsts: Url,
    xhome_streaming: Url,
    xcloud_streaming: Url,
    xcloud_free_streaming: Url,
    xbox_title_hub: Url,
    xbox_console_commands: Url,
    xbox_store_images: Url,
    microsoft_store_catalog: Url,
    game_pass_catalog: Url,
    xbox_achievements: Url,
    xbox_user_stats: Url,
    xbox_live_images: Url,
    xbox_people_hub: Url,
    xbox_media_hub: Url,
    xbox_collections: Url,
    github: Url,
}

/// A replacement base URL was rejected.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("a service URL must be an https URL, or an http URL on a loopback address")]
pub struct InvalidEndpoint;

impl Endpoints {
    /// Returns the production endpoints.
    pub fn production() -> Self {
        let parse =
            |base_url| Url::parse(base_url).expect("a production URL constant is a valid URL");
        Self {
            microsoft_login: parse(MICROSOFT_LOGIN),
            microsoft_live: parse(MICROSOFT_LIVE),
            xbox_user_auth: parse(XBOX_USER_AUTH),
            xbox_xsts: parse(XBOX_XSTS),
            xhome_streaming: parse(XHOME_STREAMING),
            xcloud_streaming: parse(XCLOUD_STREAMING),
            xcloud_free_streaming: parse(XCLOUD_FREE_STREAMING),
            xbox_title_hub: parse(XBOX_TITLE_HUB),
            xbox_console_commands: parse(XBOX_CONSOLE_COMMANDS),
            xbox_store_images: parse(XBOX_STORE_IMAGES),
            microsoft_store_catalog: parse(MICROSOFT_STORE_CATALOG),
            game_pass_catalog: parse(GAME_PASS_CATALOG),
            xbox_achievements: parse(XBOX_ACHIEVEMENTS),
            xbox_user_stats: parse(XBOX_USER_STATS),
            xbox_live_images: parse(XBOX_LIVE_IMAGES),
            xbox_people_hub: parse(XBOX_PEOPLE_HUB),
            xbox_media_hub: parse(XBOX_MEDIA_HUB),
            xbox_collections: parse(XBOX_COLLECTIONS),
            github: parse(GITHUB),
        }
    }

    /// Replaces the base URL of one service.
    pub fn with_base_url(
        mut self,
        service: Service,
        base_url: &str,
    ) -> Result<Self, InvalidEndpoint> {
        *self.base_url_mut(service) = checked_base_url(base_url)?;
        Ok(self)
    }

    /// The URL of `path` at `service`.
    pub fn url(&self, service: Service, path: &str) -> Url {
        let mut url = match service {
            Service::MicrosoftLogin => &self.microsoft_login,
            Service::MicrosoftLive => &self.microsoft_live,
            Service::XboxUserAuth => &self.xbox_user_auth,
            Service::XboxXsts => &self.xbox_xsts,
            Service::XhomeStreaming => &self.xhome_streaming,
            Service::XcloudStreaming => &self.xcloud_streaming,
            Service::XcloudFreeStreaming => &self.xcloud_free_streaming,
            Service::XboxTitleHub => &self.xbox_title_hub,
            Service::XboxConsoleCommands => &self.xbox_console_commands,
            Service::XboxStoreImages => &self.xbox_store_images,
            Service::MicrosoftStoreCatalog => &self.microsoft_store_catalog,
            Service::GamePassCatalog => &self.game_pass_catalog,
            Service::XboxAchievements => &self.xbox_achievements,
            Service::XboxUserStats => &self.xbox_user_stats,
            Service::XboxLiveImages => &self.xbox_live_images,
            Service::XboxPeopleHub => &self.xbox_people_hub,
            Service::XboxMediaHub => &self.xbox_media_hub,
            Service::XboxCollections => &self.xbox_collections,
            Service::GitHub => &self.github,
        }
        .clone();
        url.set_path(path);
        url
    }

    fn base_url_mut(&mut self, service: Service) -> &mut Url {
        match service {
            Service::MicrosoftLogin => &mut self.microsoft_login,
            Service::MicrosoftLive => &mut self.microsoft_live,
            Service::XboxUserAuth => &mut self.xbox_user_auth,
            Service::XboxXsts => &mut self.xbox_xsts,
            Service::XhomeStreaming => &mut self.xhome_streaming,
            Service::XcloudStreaming => &mut self.xcloud_streaming,
            Service::XcloudFreeStreaming => &mut self.xcloud_free_streaming,
            Service::XboxTitleHub => &mut self.xbox_title_hub,
            Service::XboxConsoleCommands => &mut self.xbox_console_commands,
            Service::XboxStoreImages => &mut self.xbox_store_images,
            Service::MicrosoftStoreCatalog => &mut self.microsoft_store_catalog,
            Service::GamePassCatalog => &mut self.game_pass_catalog,
            Service::XboxAchievements => &mut self.xbox_achievements,
            Service::XboxUserStats => &mut self.xbox_user_stats,
            Service::XboxLiveImages => &mut self.xbox_live_images,
            Service::XboxPeopleHub => &mut self.xbox_people_hub,
            Service::XboxMediaHub => &mut self.xbox_media_hub,
            Service::XboxCollections => &mut self.xbox_collections,
            Service::GitHub => &mut self.github,
        }
    }
}

/// Checks a replacement base URL of a service.
///
/// Plain `http` is accepted for a loopback host only, so that a token can
/// never be sent unencrypted to another machine.
pub fn checked_base_url(base_url: &str) -> Result<Url, InvalidEndpoint> {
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
                    .with_base_url(Service::MicrosoftLogin, base_url)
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
                    .with_base_url(Service::MicrosoftLogin, base_url)
                    .unwrap_err(),
                InvalidEndpoint,
                "{base_url}"
            );
        }
    }

    #[test]
    fn every_production_base_url_is_https() {
        let endpoints = Endpoints::production();
        for service in [
            Service::MicrosoftLogin,
            Service::MicrosoftLive,
            Service::XboxUserAuth,
            Service::XboxXsts,
            Service::XhomeStreaming,
            Service::XcloudStreaming,
            Service::XcloudFreeStreaming,
            Service::GamePassCatalog,
            Service::XboxAchievements,
            Service::XboxUserStats,
            Service::XboxLiveImages,
            Service::XboxPeopleHub,
            Service::XboxMediaHub,
            Service::XboxCollections,
            Service::GitHub,
        ] {
            assert_eq!(endpoints.url(service, "/").scheme(), "https", "{service}");
        }
    }

    #[test]
    fn joins_a_path_to_the_base_url() {
        let url =
            Endpoints::production().url(Service::MicrosoftLogin, "/consumers/oauth2/v2.0/token");

        assert_eq!(
            url.as_str(),
            "https://login.microsoftonline.com/consumers/oauth2/v2.0/token"
        );
    }
}
