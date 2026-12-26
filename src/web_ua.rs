//! The browser identity of the web client requests (DEF-UA-PER-OS, REQ-XPL-025).
//!
//! The values say the operating system of this build and the browser family of its DRM: Chrome on
//! Linux, Edge on Windows. No other operating system has a value, so a build for one stops here.
//! Used by `disney_auth` and `appletv_auth`; Netflix has its own values in `msl`.

/// The major version of the browser, the one source of all the values.
#[cfg(target_os = "linux")]
macro_rules! major {
    () => {
        "156"
    };
}
/// The Edge version of `msl::WINDOWS_UA`.
#[cfg(target_os = "windows")]
macro_rules! major {
    () => {
        "159"
    };
}

/// `<major>.0.0.0`, as the User-Agent has it.
pub(crate) const BROWSER_VERSION: &str = concat!(major!(), ".0.0.0");

#[cfg(target_os = "linux")]
mod os {
    pub const USER_AGENT: &str = concat!("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/", major!(), ".0.0.0 Safari/537.36");
    pub const SEC_CH_UA: &str = concat!("\"Chromium\";v=\"", major!(), "\", \"Google Chrome\";v=\"", major!(), "\"");
    pub const SEC_CH_UA_PLATFORM: &str = "\"Linux\"";
}

#[cfg(target_os = "windows")]
mod os {
    pub const USER_AGENT: &str =
        concat!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/", major!(), ".0.0.0 Safari/537.36 Edg/", major!(), ".0.0.0");
    pub const SEC_CH_UA: &str = concat!("\"Chromium\";v=\"", major!(), "\", \"Microsoft Edge\";v=\"", major!(), "\"");
    pub const SEC_CH_UA_PLATFORM: &str = "\"Windows\"";
}

/// `User-Agent`.
pub const fn user_agent() -> &'static str {
    os::USER_AGENT
}

/// `sec-ch-ua`.
pub const fn sec_ch_ua() -> &'static str {
    os::SEC_CH_UA
}

/// `sec-ch-ua-platform`, with its quotes.
pub const fn sec_ch_ua_platform() -> &'static str {
    os::SEC_CH_UA_PLATFORM
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact values the Linux build sent before this module.
    #[cfg(target_os = "linux")]
    #[test]
    fn web_ua_linux_is_chrome() {
        assert_eq!(user_agent(), "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/156.0.0.0 Safari/537.36");
        assert_eq!(sec_ch_ua(), r#""Chromium";v="156", "Google Chrome";v="156""#);
        assert_eq!(sec_ch_ua_platform(), r#""Linux""#);
        assert_eq!(BROWSER_VERSION, "156.0.0.0");
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn web_ua_windows_is_edge() {
        assert_eq!(user_agent(), crate::msl::WINDOWS_UA);
        assert!(user_agent().contains("(Windows NT 10.0; Win64; x64)") && user_agent().contains(" Edg/"));
        assert_eq!(sec_ch_ua(), r#""Chromium";v="159", "Microsoft Edge";v="159""#);
        assert_eq!(sec_ch_ua_platform(), r#""Windows""#);
        for v in [user_agent(), sec_ch_ua(), sec_ch_ua_platform()] {
            assert!(!v.contains("Linux"), "{v}");
        }
    }

    /// The 3 values have the same major version.
    #[test]
    fn web_ua_one_major_version() {
        let major = BROWSER_VERSION.split('.').next().unwrap();
        assert!(user_agent().contains(&format!("Chrome/{major}.")));
        assert_eq!(sec_ch_ua().matches(&format!("v=\"{major}\"")).count(), 2);
    }
}
