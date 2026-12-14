//! B4-WIRE: connects `events::Reporter` to the play paths (browse and the play command).
//!
//! - Builds `events::Session` from the opened title (xid, video id, `catalog::Details`).
//! - Turns player state into `events::Input` about once a second.
//! - `--fake` uses a sender that only writes log lines (nothing goes to Netflix).
