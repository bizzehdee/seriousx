//! The description of the client that every request carries.
//!
//! Both values are those of `xbox-xcloud-player` (see `NOTICE`). They
//! describe a browser on Windows, or on Android for a 720p stream.

pub(crate) const CLIENT_HEADER: &str = "x-gssv-client";
pub(crate) const CLIENT_VALUE: &str = "XboxComBrowser";

pub(crate) const DEVICE_INFO_HEADER: &str = "x-ms-device-info";

/// The device information with `os.name` as `$os`.
macro_rules! device_info {
    ($os:literal) => {
        concat!(
            r#"{"appInfo":{"env":{"clientAppId":"www.xbox.com","clientAppType":"browser","#,
            r#""clientAppVersion":"21.1.98","clientSdkVersion":"8.5.3","httpEnvironment":"prod","#,
            r#""sdkInstallId":""}},"dev":{"hw":{"make":"Microsoft","model":"unknown","sdktype":"web"},"#,
            r#""os":{"name":""#,
            $os,
            r#"","ver":"22631.2715","platform":"desktop"},"#,
            r#""displayInfo":{"dimensions":{"widthInPixels":1920,"heightInPixels":1080},"#,
            r#""pixelDensity":{"dpiX":2,"dpiY":2}},"#,
            r#""browser":{"browserName":"chrome","browserVersion":"119.0"}}}"#,
        )
    };
}

/// The highest resolution the client asks the service for. The service
/// chooses by the system the client reports, as both references do
/// (`docs/decisions/m9-stream-resolution.md`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum StreamResolution {
    /// Full: the console's own output size; the client reports Windows.
    #[default]
    Full,
    /// Reduced: 720p, as the references label it; the client reports Android.
    Reduced,
}

impl StreamResolution {
    /// The `x-ms-device-info` value that asks for this resolution.
    pub(crate) fn device_info(self) -> &'static str {
        match self {
            Self::Full => device_info!("windows"),
            Self::Reduced => device_info!("android"),
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn the_device_information_is_json_that_names_the_system() {
        for (resolution, system) in [
            (StreamResolution::Full, "windows"),
            (StreamResolution::Reduced, "android"),
        ] {
            let value: Value = serde_json::from_str(resolution.device_info()).unwrap();

            assert_eq!(value["dev"]["os"]["name"], system);
            assert_eq!(value["dev"]["os"]["platform"], "desktop");
            assert_eq!(value["appInfo"]["env"]["clientAppId"], "www.xbox.com");
            assert_eq!(
                value["dev"]["displayInfo"]["dimensions"]["heightInPixels"],
                1080
            );
        }
    }

    #[test]
    fn the_default_is_full() {
        assert_eq!(StreamResolution::default(), StreamResolution::Full);
    }
}
