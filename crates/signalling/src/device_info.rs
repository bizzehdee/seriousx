//! The description of the client that every request carries.
//!
//! Both values are those of `xbox-xcloud-player` (see `NOTICE`). They
//! describe a browser on Windows.

pub(crate) const CLIENT_HEADER: &str = "x-gssv-client";
pub(crate) const CLIENT_VALUE: &str = "XboxComBrowser";

pub(crate) const DEVICE_INFO_HEADER: &str = "x-ms-device-info";
/// The operating system name `windows` is what makes the service offer
/// 1080p: the reference sends `android` when its option `force_1080p` is off.
pub(crate) const DEVICE_INFO_VALUE: &str = concat!(
    r#"{"appInfo":{"env":{"clientAppId":"www.xbox.com","clientAppType":"browser","#,
    r#""clientAppVersion":"21.1.98","clientSdkVersion":"8.5.3","httpEnvironment":"prod","#,
    r#""sdkInstallId":""}},"dev":{"hw":{"make":"Microsoft","model":"unknown","sdktype":"web"},"#,
    r#""os":{"name":"windows","ver":"22631.2715","platform":"desktop"},"#,
    r#""displayInfo":{"dimensions":{"widthInPixels":1920,"heightInPixels":1080},"#,
    r#""pixelDensity":{"dpiX":2,"dpiY":2}},"#,
    r#""browser":{"browserName":"chrome","browserVersion":"119.0"}}}"#,
);

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    #[test]
    fn the_device_information_is_json_that_names_windows() {
        let value: Value = serde_json::from_str(DEVICE_INFO_VALUE).unwrap();

        assert_eq!(value["dev"]["os"]["name"], "windows");
        assert_eq!(value["appInfo"]["env"]["clientAppId"], "www.xbox.com");
        assert_eq!(
            value["dev"]["displayInfo"]["dimensions"]["heightInPixels"],
            1080
        );
    }
}
