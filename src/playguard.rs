//! Play guard (DEF-LEASE-SVC-GUARD): a run under a playback lease plays only the leased service.
//! `tools/nflease.py run --service S` sets `OMNIPLAY_PLAY_ONLY=S` (`netflix`, `disney` or `appletv`).
//! Not set, or empty: every service plays, as before (the user's own omniplay). Set: a play of
//! another service is refused before any manifest or license request; a value of no known
//! service refuses every play. The public test content (`play --fake`) is no service: no check.
//! A refusal logs `[play] refused service=<service> only=<value>` and shows `Refused::message`.

/// The environment variable set by `nflease.py run`.
pub const ENV: &str = "OMNIPLAY_PLAY_ONLY";

/// A refused play.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    /// The service of the play (`ServiceId::name`).
    pub service: String,
    /// The value of `OMNIPLAY_PLAY_ONLY`.
    pub only: String,
}

impl Refused {
    /// The log line: `[play] refused service=<service> only=<value>`.
    pub fn log_line(&self) -> String {
        format!("[play] refused service={} only={}", self.service, self.only)
    }

    /// The one line for the user.
    pub fn message(&self) -> String {
        format!("無法播放：這次執行只允許播放 {}。", self.only)
    }
}

/// `OMNIPLAY_PLAY_ONLY`: `None` when not set or empty.
pub fn from_env() -> Option<String> {
    value(std::env::var(ENV).ok())
}

/// The guard value of the variable's value `v`: an empty value is no guard.
pub fn value(v: Option<String>) -> Option<String> {
    v.filter(|v| !v.is_empty())
}

/// Allow or refuse a play of `service` (`ServiceId::name`) under `only` (`from_env`).
pub fn check(only: Option<&str>, service: &str) -> Result<(), Refused> {
    match only {
        Some(o) if o != service => Err(Refused { service: service.to_string(), only: o.to_string() }),
        _ => Ok(()),
    }
}

/// `check` with `from_env`; a refusal prints its log line on stderr.
pub fn check_env(service: &str) -> Result<(), Refused> {
    let r = check(from_env().as_deref(), service);
    if let Err(e) = &r {
        eprintln!("{}", e.log_line());
    }
    r
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_set_or_empty_allows_all() {
        assert_eq!(value(None), None);
        assert_eq!(value(Some(String::new())), None);
        assert_eq!(value(Some("disney".into())).as_deref(), Some("disney"));
        for only in [None, value(Some(String::new()))] {
            assert_eq!(check(only.as_deref(), "netflix"), Ok(()));
            assert_eq!(check(only.as_deref(), "disney"), Ok(()));
        }
    }

    #[test]
    fn leased_service_plays() {
        assert_eq!(check(Some("disney"), "disney"), Ok(()));
        assert_eq!(check(Some("netflix"), "netflix"), Ok(()));
    }

    #[test]
    fn other_service_refused() {
        let e = check(Some("disney"), "netflix").unwrap_err();
        assert_eq!(e.log_line(), "[play] refused service=netflix only=disney");
        assert_eq!(e.message(), "無法播放：這次執行只允許播放 disney。");
        assert!(check(Some("netflix"), "disney").is_err());
    }

    /// REQ-ATV-020: `appletv` is a service of its own.
    #[test]
    fn appletv_only() {
        assert_eq!(check(Some("appletv"), "appletv"), Ok(()));
        assert_eq!(check(Some("appletv"), "netflix").unwrap_err().log_line(), "[play] refused service=netflix only=appletv");
        for only in ["netflix", "disney"] {
            assert_eq!(check(Some(only), "appletv").unwrap_err().log_line(), format!("[play] refused service=appletv only={only}"));
        }
    }

    #[test]
    fn unknown_value_refuses_all() {
        for s in ["netflix", "disney"] {
            let e = check(Some("hbo"), s).unwrap_err();
            assert_eq!(e.log_line(), format!("[play] refused service={s} only=hbo"));
        }
        // Case and spaces are not normalised: refused.
        assert!(check(Some("Netflix"), "netflix").is_err());
        assert!(check(Some(" netflix"), "netflix").is_err());
    }
}
