//! YouTube SABR requests and UMP responses (Y-SABR, REQ-YT-010, 011).
//!
//! The YouTube web client gets its media through SABR: the client POSTs a
//! protobuf `VideoPlaybackAbrRequest`, and the server answers with UMP data
//! (`docs/youtube/research.md` 1.3 and 3). This module has only the protocol
//! layer: it encodes the request and parses the response. It does not send
//! requests and it is not connected to the player.
//!
//! - UMP: a sequence of parts. Each part is a part type, a part size and
//!   `size` bytes of data. Type and size use the UMP variable-length integer
//!   (1 to 5 bytes, the first byte gives the length). [`UmpReader`] accepts
//!   the data in chunks of any size; a part can span chunks.
//! - [`ResponseReader`] decodes the parts that this module knows into
//!   [`Event`]s. It skips other part types and logs only the type number and
//!   the size.
//! - `CUEPOINT_LIST` gives the server-inserted ad positions
//!   ([`AdCuepoint`]). The reader gives every cue point to the caller. It
//!   does not drop or filter ads (decision 54, SSAI).
//! - Every failure is a [`ProtocolChanged`] error with the field name. The
//!   caller stops playback and shows [`ProtocolChanged::USER_MESSAGE`]. The
//!   caller does not change to another client identity or another stream.
//! - Log lines and `Debug` output never contain the values of
//!   `playbackCookie`, `videoPlaybackUstreamerConfig`, the PO token or the
//!   redirect URL. They show only the field name and the length.
//!
//! The protobuf messages are a subset of googlevideo (GV) commit
//! `407a418cf23d2a17fb82d32ca3b04a8bc0521bb0`. The source of truth is
//! `proto/youtube/sabr.proto`. The structs below are hand-written
//! `prost::Message` types with the same field numbers; the test
//! `structs_match_proto_file` checks that they agree.

use std::collections::{BTreeMap, HashSet};
use std::fmt;

use prost::Message;

// ---------------------------------------------------------------------------
// Errors
// ---------------------------------------------------------------------------

/// Why a part of the protocol could not be used.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cause {
    /// A size is not possible (too large, or too small for its content).
    Length(u64),
    /// A value that must be known is not known (the number is the value).
    Unknown(u64),
    /// The data ends inside a part.
    Truncated,
    /// The protobuf decoder failed. The text has only message and field
    /// names from `prost`, never field values.
    Decode(String),
    /// A field that must be present is missing.
    Missing,
}

impl fmt::Display for Cause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Length(n) => write!(f, "bad length {n}"),
            Cause::Unknown(v) => write!(f, "unknown value {v}"),
            Cause::Truncated => f.write_str("data truncated"),
            Cause::Decode(m) => write!(f, "protobuf decode failed: {m}"),
            Cause::Missing => f.write_str("required field missing"),
        }
    }
}

/// The service protocol is not what this module expects (REQ-YT-011).
///
/// The caller stops playback, logs the error and shows
/// [`ProtocolChanged::USER_MESSAGE`]. It does not retry with another client
/// identity or another stream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProtocolChanged {
    /// The field that failed, for example `UMP.part_size` or
    /// `MediaHeader`.
    pub field: &'static str,
    pub cause: Cause,
}

impl ProtocolChanged {
    /// Text for the user (REQ-YT-011).
    pub const USER_MESSAGE: &'static str = "服務協定改變";

    fn new(field: &'static str, cause: Cause) -> Self {
        let e = ProtocolChanged { field, cause };
        eprintln!("youtube_sabr: {e}");
        e
    }
}

impl fmt::Display for ProtocolChanged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "SABR protocol changed at field {}: {}",
            self.field, self.cause
        )
    }
}

impl std::error::Error for ProtocolChanged {}

pub type Result<T> = std::result::Result<T, ProtocolChanged>;

// ---------------------------------------------------------------------------
// UMP
// ---------------------------------------------------------------------------

/// UMP part types that [`ResponseReader`] decodes (GV `ump_part_id.proto`).
pub mod part {
    pub const MEDIA_HEADER: u32 = 20;
    pub const MEDIA: u32 = 21;
    pub const MEDIA_END: u32 = 22;
    pub const NEXT_REQUEST_POLICY: u32 = 35;
    pub const FORMAT_INITIALIZATION_METADATA: u32 = 42;
    pub const SABR_REDIRECT: u32 = 43;
    pub const SABR_ERROR: u32 = 44;
    /// GV `ump_part_id.proto:26`: the client must ask for the `player` response again (decision 226).
    pub const RELOAD_PLAYER_RESPONSE: u32 = 46;
    /// GV `ump_part_id.proto`: the state of a live stream.
    pub const LIVE_METADATA: u32 = 31;
    /// GV `ump_part_id.proto`: the server moves the play position of a live stream.
    pub const SABR_SEEK: u32 = 45;
    /// GV `protos/video_streaming/ump_part_id.proto:37`.
    pub const SABR_CONTEXT_UPDATE: u32 = 57;
    pub const STREAM_PROTECTION_STATUS: u32 = 58;
    /// GV `ump_part_id.proto:39`.
    pub const SABR_CONTEXT_SENDING_POLICY: u32 = 59;
    /// GV `ump_part_id.proto:47`. A message for the user interface. It has
    /// no part in the send rules of the contexts.
    pub const SNACKBAR_MESSAGE: u32 = 67;
    pub const CUEPOINT_LIST: u32 = 69;
}

/// Largest part size that the reader accepts. A media part holds at most one
/// segment (about 1 to 5 MB in GV's examples). A larger size is a length
/// error, not a reason to buffer without limit.
pub const MAX_PART_SIZE: u64 = 64 << 20;

/// Reads one UMP variable-length integer from the start of `b`.
///
/// Returns the value and the number of bytes used, or `None` when `b` is too
/// short. The first byte gives the length (GV `UmpReader.readVarInt`):
/// `0xxxxxxx` 1 byte, `10xxxxxx` 2, `110xxxxx` 3, `1110xxxx` 4, and
/// `1111xxxx` 5 (the value is the next 4 bytes, little endian).
pub fn read_varint(b: &[u8]) -> Option<(u32, usize)> {
    let first = *b.first()?;
    let len = match first {
        0x00..=0x7f => 1,
        0x80..=0xbf => 2,
        0xc0..=0xdf => 3,
        0xe0..=0xef => 4,
        _ => 5,
    };
    if b.len() < len {
        return None;
    }
    let v = match len {
        1 => u32::from(first),
        2 => u32::from(first & 0x3f) | u32::from(b[1]) << 6,
        3 => u32::from(first & 0x1f) | u32::from(b[1]) << 5 | u32::from(b[2]) << 13,
        4 => {
            u32::from(first & 0x0f)
                | u32::from(b[1]) << 4
                | u32::from(b[2]) << 12
                | u32::from(b[3]) << 20
        }
        _ => u32::from_le_bytes([b[1], b[2], b[3], b[4]]),
    };
    Some((v, len))
}

/// Writes one UMP variable-length integer in its shortest form
/// (GV `UmpWriter.writeVarInt`).
pub fn write_varint(out: &mut Vec<u8>, v: u32) {
    match v {
        0..=0x7f => out.push(v as u8),
        0x80..=0x3fff => out.extend([(v & 0x3f) as u8 | 0x80, (v >> 6) as u8]),
        0x4000..=0x1f_ffff => {
            out.extend([(v & 0x1f) as u8 | 0xc0, (v >> 5) as u8, (v >> 13) as u8])
        }
        0x20_0000..=0x0fff_ffff => out.extend([
            (v & 0x0f) as u8 | 0xe0,
            (v >> 4) as u8,
            (v >> 12) as u8,
            (v >> 20) as u8,
        ]),
        _ => {
            out.push(0xf0);
            out.extend(v.to_le_bytes());
        }
    }
}

/// Appends one UMP part (type, size, data) to `out`.
pub fn write_part(out: &mut Vec<u8>, kind: u32, data: &[u8]) {
    write_varint(out, kind);
    write_varint(out, data.len() as u32);
    out.extend_from_slice(data);
}

/// One complete UMP part.
#[derive(Clone, PartialEq, Eq)]
pub struct Part {
    pub kind: u32,
    pub data: Vec<u8>,
}

impl fmt::Debug for Part {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Part {{ kind: {}, data: <{} bytes> }}",
            self.kind,
            self.data.len()
        )
    }
}

/// Splits a UMP byte stream into parts. The data can arrive in chunks of any
/// size.
#[derive(Default)]
pub struct UmpReader {
    buf: Vec<u8>,
}

impl UmpReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds `chunk` and returns every part that is now complete.
    pub fn feed(&mut self, chunk: &[u8]) -> Result<Vec<Part>> {
        self.buf.extend_from_slice(chunk);
        let mut parts = Vec::new();
        let mut pos = 0;
        loop {
            let rest = &self.buf[pos..];
            let Some((kind, n1)) = read_varint(rest) else {
                break;
            };
            let Some((size, n2)) = read_varint(&rest[n1..]) else {
                break;
            };
            if u64::from(size) > MAX_PART_SIZE {
                self.buf.clear();
                return Err(ProtocolChanged::new(
                    "UMP.part_size",
                    Cause::Length(size.into()),
                ));
            }
            let start = n1 + n2;
            let end = start + size as usize;
            if rest.len() < end {
                break;
            }
            parts.push(Part {
                kind,
                data: rest[start..end].to_vec(),
            });
            pos += end;
        }
        self.buf.drain(..pos);
        Ok(parts)
    }

    /// Call when the response body ends. Fails if the data stopped inside a
    /// part.
    pub fn finish(&self) -> Result<()> {
        if self.buf.is_empty() {
            return Ok(());
        }
        let header_done = read_varint(&self.buf)
            .and_then(|(_, n)| read_varint(&self.buf[n..]))
            .is_some();
        let field = if header_done {
            "UMP.part_data"
        } else {
            "UMP.part_header"
        };
        Err(ProtocolChanged::new(field, Cause::Truncated))
    }
}

// ---------------------------------------------------------------------------
// Protobuf messages (see proto/youtube/sabr.proto)
// ---------------------------------------------------------------------------

/// Writes `<N bytes>` for a secret byte field.
struct Len<'a>(&'a Option<Vec<u8>>);

impl fmt::Debug for Len<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some(v) => write!(f, "<{} bytes>", v.len()),
            None => f.write_str("None"),
        }
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct FormatId {
    #[prost(int32, optional, tag = "1")]
    pub itag: Option<i32>,
    #[prost(uint64, optional, tag = "2")]
    pub last_modified: Option<u64>,
    #[prost(string, optional, tag = "3")]
    pub xtags: Option<String>,
}

impl Eq for FormatId {}

#[derive(Clone, PartialEq, Message)]
pub struct Range {
    #[prost(int32, optional, tag = "1")]
    pub legacy_start: Option<i32>,
    #[prost(int32, optional, tag = "2")]
    pub legacy_end: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub start: Option<i32>,
    #[prost(int32, optional, tag = "4")]
    pub end: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct TimeRange {
    #[prost(int64, optional, tag = "1")]
    pub start_ticks: Option<i64>,
    #[prost(int64, optional, tag = "2")]
    pub duration_ticks: Option<i64>,
    #[prost(int32, optional, tag = "3")]
    pub timescale: Option<i32>,
}

/// A range of segments that the client already has.
#[derive(Clone, PartialEq, Message)]
pub struct BufferedRange {
    #[prost(message, required, tag = "1")]
    pub format_id: FormatId,
    #[prost(int64, required, tag = "2")]
    pub start_time_ms: i64,
    #[prost(int64, required, tag = "3")]
    pub duration_ms: i64,
    #[prost(int32, required, tag = "4")]
    pub start_segment_index: i32,
    #[prost(int32, required, tag = "5")]
    pub end_segment_index: i32,
    #[prost(message, optional, tag = "6")]
    pub time_range: Option<TimeRange>,
}

#[derive(Clone, PartialEq, Message)]
pub struct ClientAbrState {
    #[prost(int64, optional, tag = "13")]
    pub time_since_last_manual_format_selection_ms: Option<i64>,
    #[prost(int32, optional, tag = "16")]
    pub last_manual_selected_resolution: Option<i32>,
    #[prost(int32, optional, tag = "18")]
    pub client_viewport_width: Option<i32>,
    #[prost(int32, optional, tag = "19")]
    pub client_viewport_height: Option<i32>,
    #[prost(int32, optional, tag = "21")]
    pub sticky_resolution: Option<i32>,
    #[prost(int64, optional, tag = "23")]
    pub bandwidth_estimate_bytes_per_sec: Option<i64>,
    #[prost(int64, optional, tag = "28")]
    pub player_time_ms: Option<i64>,
    #[prost(int32, optional, tag = "34")]
    pub visibility: Option<i32>,
    #[prost(float, optional, tag = "35")]
    pub playback_rate: Option<f32>,
    #[prost(int32, optional, tag = "40")]
    pub enabled_track_types_bitfield: Option<i32>,
    #[prost(bool, optional, tag = "46")]
    pub drc_enabled: Option<bool>,
    #[prost(string, optional, tag = "69")]
    pub audio_track_id: Option<String>,
    #[prost(message, optional, tag = "38")]
    pub media_capabilities: Option<MediaCapabilities>,
    #[prost(message, optional, tag = "72")]
    pub quality_limits: Option<QualityLimits>,
}

/// f38 of `ClientAbrState`: the formats the client can decode (decision 215).
#[derive(Clone, PartialEq, Message)]
pub struct MediaCapabilities {
    #[prost(message, repeated, tag = "1")]
    pub video: Vec<VideoFormatCapability>,
    #[prost(message, repeated, tag = "2")]
    pub audio: Vec<AudioFormatCapability>,
}

#[derive(Clone, PartialEq, Message)]
pub struct VideoFormatCapability {
    /// 2 avc1, 4 VP9, 8 AV1.
    #[prost(int32, optional, tag = "1")]
    pub codec: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub max_height: Option<i32>,
    #[prost(int32, optional, tag = "4")]
    pub max_width: Option<i32>,
    #[prost(int32, optional, tag = "11")]
    pub max_fps: Option<i32>,
    #[prost(int32, optional, tag = "15")]
    pub f15: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct AudioFormatCapability {
    /// 1 AAC, 3 Opus.
    #[prost(int32, optional, tag = "1")]
    pub codec: Option<i32>,
    #[prost(int32, optional, tag = "2")]
    pub f2: Option<i32>,
    #[prost(int32, optional, tag = "6")]
    pub f6: Option<i32>,
}

/// f72 of `ClientAbrState`.
#[derive(Clone, PartialEq, Message)]
pub struct QualityLimits {
    #[prost(int32, optional, tag = "2")]
    pub f2: Option<i32>,
    #[prost(int32, optional, tag = "5")]
    pub f5: Option<i32>,
}

/// GV `StreamerContext.ClientInfo`.
#[derive(Clone, PartialEq, Message)]
pub struct ClientInfo {
    #[prost(string, optional, tag = "1")]
    pub hl: Option<String>,
    #[prost(string, optional, tag = "12")]
    pub device_make: Option<String>,
    #[prost(string, optional, tag = "13")]
    pub device_model: Option<String>,
    #[prost(int32, optional, tag = "16")]
    pub client_name: Option<i32>,
    #[prost(string, optional, tag = "17")]
    pub client_version: Option<String>,
    #[prost(string, optional, tag = "18")]
    pub os_name: Option<String>,
    #[prost(string, optional, tag = "19")]
    pub os_version: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct StreamerContext {
    #[prost(message, optional, tag = "1")]
    pub client_info: Option<ClientInfo>,
    #[prost(bytes = "vec", optional, tag = "2")]
    pub po_token: Option<Vec<u8>>,
    #[prost(bytes = "vec", optional, tag = "3")]
    pub playback_cookie: Option<Vec<u8>>,
    /// GV `streamer_context.proto:34`.
    #[prost(message, repeated, tag = "5")]
    pub sabr_contexts: Vec<SabrContext>,
    /// GV `streamer_context.proto:35`.
    #[prost(int32, repeated, packed = "false", tag = "6")]
    pub unsent_sabr_contexts: Vec<i32>,
}

/// GV `StreamerContext.SabrContext` (`streamer_context.proto:15`). `Debug`
/// shows the type and the length of the value, not the value.
#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SabrContext {
    #[prost(int32, optional, tag = "1")]
    pub r#type: Option<i32>,
    #[prost(bytes = "vec", optional, tag = "2")]
    pub value: Option<Vec<u8>>,
}

impl fmt::Debug for SabrContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SabrContext")
            .field("type", &self.r#type)
            .field("value", &Len(&self.value))
            .finish()
    }
}

/// GV `SabrContextUpdate` (`sabr_context_update.proto:4`).
#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SabrContextUpdate {
    #[prost(int32, optional, tag = "1")]
    pub r#type: Option<i32>,
    #[prost(int32, optional, tag = "2")]
    pub scope: Option<i32>,
    #[prost(bytes = "vec", optional, tag = "3")]
    pub value: Option<Vec<u8>>,
    #[prost(bool, optional, tag = "4")]
    pub send_by_default: Option<bool>,
    /// 0 unspecified, 1 overwrite, 2 keep existing.
    #[prost(int32, optional, tag = "5")]
    pub write_policy: Option<i32>,
}

impl fmt::Debug for SabrContextUpdate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SabrContextUpdate")
            .field("type", &self.r#type)
            .field("scope", &self.scope)
            .field("value", &Len(&self.value))
            .field("send_by_default", &self.send_by_default)
            .field("write_policy", &self.write_policy)
            .finish()
    }
}

/// GV `SabrContextSendingPolicy` (`sabr_context_sending_policy.proto:4`).
#[derive(Clone, PartialEq, Message)]
pub struct SabrContextSendingPolicy {
    #[prost(int32, repeated, packed = "false", tag = "1")]
    pub start_policy: Vec<i32>,
    #[prost(int32, repeated, packed = "false", tag = "2")]
    pub stop_policy: Vec<i32>,
    #[prost(int32, repeated, packed = "false", tag = "3")]
    pub discard_policy: Vec<i32>,
}

/// The contexts that the server asked the client to keep, with the rule of
/// GV `SabrStream.ts` (lines 754 to 797 and `prepareSabrContexts`, 958 to
/// 967). Not `Debug`-printing values: see [`SabrContext`].
#[derive(Default, Debug)]
pub struct SabrContexts {
    updates: std::collections::BTreeMap<i32, SabrContextUpdate>,
    active: std::collections::BTreeSet<i32>,
}

impl SabrContexts {
    /// A context update part. An update without a type or a value is ignored.
    /// `KEEP_EXISTING` (2) does not replace a context of the same type.
    pub fn update(&mut self, u: SabrContextUpdate) {
        let Some(t) = u.r#type else { return };
        if u.value.as_ref().is_none_or(Vec::is_empty) {
            return;
        }
        if u.write_policy == Some(2) && self.updates.contains_key(&t) {
            return;
        }
        if u.send_by_default == Some(true) {
            self.active.insert(t);
        }
        self.updates.insert(t, u);
    }

    /// A sending policy part: start, stop (still kept), discard (forget).
    pub fn policy(&mut self, p: &SabrContextSendingPolicy) {
        self.active.extend(p.start_policy.iter().copied());
        for t in &p.stop_policy {
            self.active.remove(t);
        }
        for t in &p.discard_policy {
            self.updates.remove(t);
        }
    }

    /// Forget all (the player response is loaded again).
    pub fn clear(&mut self) {
        self.updates.clear();
        self.active.clear();
    }

    /// The fields of the next request: the active contexts, and the types of
    /// the kept ones that are not active.
    pub fn prepare(&self) -> (Vec<SabrContext>, Vec<i32>) {
        let mut sent = Vec::new();
        let mut unsent = Vec::new();
        for (t, u) in &self.updates {
            if self.active.contains(t) {
                sent.push(SabrContext { r#type: Some(*t), value: u.value.clone() });
            } else {
                unsent.push(*t);
            }
        }
        (sent, unsent)
    }
}

impl fmt::Debug for StreamerContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StreamerContext")
            .field("client_info", &self.client_info)
            .field("po_token", &Len(&self.po_token))
            .field("playback_cookie", &Len(&self.playback_cookie))
            .field("sabr_contexts", &self.sabr_contexts)
            .field("unsent_sabr_contexts", &self.unsent_sabr_contexts)
            .finish()
    }
}

/// The SABR request body.
#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct VideoPlaybackAbrRequest {
    #[prost(message, optional, tag = "1")]
    pub client_abr_state: Option<ClientAbrState>,
    #[prost(message, repeated, tag = "2")]
    pub initialization_format_ids: Vec<FormatId>,
    #[prost(message, repeated, tag = "3")]
    pub buffered_ranges: Vec<BufferedRange>,
    #[prost(bytes = "vec", optional, tag = "5")]
    pub video_playback_ustreamer_config: Option<Vec<u8>>,
    #[prost(message, repeated, tag = "16")]
    pub selected_audio_format_ids: Vec<FormatId>,
    #[prost(message, repeated, tag = "17")]
    pub selected_video_format_ids: Vec<FormatId>,
    #[prost(message, optional, tag = "19")]
    pub streamer_context: Option<StreamerContext>,
}

impl fmt::Debug for VideoPlaybackAbrRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VideoPlaybackAbrRequest")
            .field("client_abr_state", &self.client_abr_state)
            .field("initialization_format_ids", &self.initialization_format_ids)
            .field("buffered_ranges", &self.buffered_ranges)
            .field(
                "video_playback_ustreamer_config",
                &Len(&self.video_playback_ustreamer_config),
            )
            .field("selected_audio_format_ids", &self.selected_audio_format_ids)
            .field("selected_video_format_ids", &self.selected_video_format_ids)
            .field("streamer_context", &self.streamer_context)
            .finish()
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct MediaHeader {
    #[prost(uint32, optional, tag = "1")]
    pub header_id: Option<u32>,
    #[prost(string, optional, tag = "2")]
    pub video_id: Option<String>,
    #[prost(int32, optional, tag = "3")]
    pub itag: Option<i32>,
    #[prost(uint64, optional, tag = "4")]
    pub lmt: Option<u64>,
    #[prost(string, optional, tag = "5")]
    pub xtags: Option<String>,
    #[prost(int64, optional, tag = "6")]
    pub segment_byte_range_start: Option<i64>,
    /// GV `CompressionType`: 0 none, 1 gzip, 2 brotli.
    #[prost(int32, optional, tag = "7")]
    pub compression_type: Option<i32>,
    #[prost(bool, optional, tag = "8")]
    pub is_initialization_segment: Option<bool>,
    #[prost(int32, optional, tag = "9")]
    pub segment_num: Option<i32>,
    #[prost(int64, optional, tag = "10")]
    pub bitrate_bps: Option<i64>,
    #[prost(int64, optional, tag = "11")]
    pub start_ms: Option<i64>,
    #[prost(int64, optional, tag = "12")]
    pub duration_ms: Option<i64>,
    #[prost(message, optional, tag = "13")]
    pub format_id: Option<FormatId>,
    #[prost(int64, optional, tag = "14")]
    pub segment_length_bytes: Option<i64>,
    #[prost(message, optional, tag = "15")]
    pub time_range: Option<TimeRange>,
    #[prost(uint64, optional, tag = "16")]
    pub segment_lmt: Option<u64>,
    #[prost(int64, optional, tag = "17")]
    pub offset_from_start_of_segment: Option<i64>,
    #[prost(int64, optional, tag = "18")]
    pub partial_bytes_to_return: Option<i64>,
}

#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct NextRequestPolicy {
    #[prost(int32, optional, tag = "1")]
    pub target_audio_readahead_ms: Option<i32>,
    #[prost(int32, optional, tag = "2")]
    pub target_video_readahead_ms: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub max_time_since_last_request_ms: Option<i32>,
    #[prost(int32, optional, tag = "4")]
    pub backoff_time_ms: Option<i32>,
    #[prost(int32, optional, tag = "5")]
    pub min_audio_readahead_ms: Option<i32>,
    #[prost(int32, optional, tag = "6")]
    pub min_video_readahead_ms: Option<i32>,
    #[prost(bytes = "vec", optional, tag = "7")]
    pub playback_cookie: Option<Vec<u8>>,
    #[prost(string, optional, tag = "8")]
    pub video_id: Option<String>,
    #[prost(bool, optional, tag = "9")]
    pub send_initial_sabr_request: Option<bool>,
}

impl fmt::Debug for NextRequestPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("NextRequestPolicy")
            .field("target_audio_readahead_ms", &self.target_audio_readahead_ms)
            .field("target_video_readahead_ms", &self.target_video_readahead_ms)
            .field(
                "max_time_since_last_request_ms",
                &self.max_time_since_last_request_ms,
            )
            .field("backoff_time_ms", &self.backoff_time_ms)
            .field("min_audio_readahead_ms", &self.min_audio_readahead_ms)
            .field("min_video_readahead_ms", &self.min_video_readahead_ms)
            .field("playback_cookie", &Len(&self.playback_cookie))
            .field("video_id", &self.video_id)
            .field("send_initial_sabr_request", &self.send_initial_sabr_request)
            .finish()
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct FormatInitializationMetadata {
    #[prost(string, optional, tag = "1")]
    pub video_id: Option<String>,
    #[prost(message, optional, tag = "2")]
    pub format_id: Option<FormatId>,
    #[prost(int64, optional, tag = "3")]
    pub end_time_ms: Option<i64>,
    #[prost(int64, optional, tag = "4")]
    pub end_segment_num: Option<i64>,
    #[prost(string, optional, tag = "5")]
    pub mime_type: Option<String>,
    #[prost(message, optional, tag = "6")]
    pub init_segment_range: Option<Range>,
    #[prost(message, optional, tag = "7")]
    pub index_range: Option<Range>,
    #[prost(int64, optional, tag = "9")]
    pub end_time_ticks: Option<i64>,
    #[prost(int64, optional, tag = "10")]
    pub end_time_timescale: Option<i64>,
}

/// The redirect URL carries signed stream parameters, so `Debug` shows only
/// its length.
#[derive(Clone, PartialEq, Message)]
#[prost(skip_debug)]
pub struct SabrRedirect {
    #[prost(string, optional, tag = "1")]
    pub url: Option<String>,
}

impl fmt::Debug for SabrRedirect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.url {
            Some(u) => write!(f, "SabrRedirect {{ url: <{} bytes> }}", u.len()),
            None => f.write_str("SabrRedirect { url: None }"),
        }
    }
}

#[derive(Clone, PartialEq, Message)]
pub struct SabrError {
    #[prost(string, optional, tag = "1")]
    pub r#type: Option<String>,
    #[prost(int32, optional, tag = "2")]
    pub code: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct StreamProtectionStatus {
    /// 1 ok, 2 pending (a PO token is needed soon), 3 rejected (GV
    /// `SabrStream.ts`, BG `README.md:284-288`).
    #[prost(int32, optional, tag = "1")]
    pub status: Option<i32>,
    #[prost(int32, optional, tag = "2")]
    pub max_retries: Option<i32>,
}

#[derive(Clone, PartialEq, Message)]
pub struct Cuepoint {
    /// 1 is an ad (GV note).
    #[prost(int32, optional, tag = "1")]
    pub r#type: Option<i32>,
    /// GV `Cuepoint.CuepointEvent`: 1 START, 2 CONTINUE, 3 STOP,
    /// 4 INSERTION, 5 PREDICT_START, 6 PREFETCH.
    #[prost(int32, optional, tag = "2")]
    pub event: Option<i32>,
    #[prost(double, optional, tag = "3")]
    pub total_duration_sec: Option<f64>,
    #[prost(double, optional, tag = "4")]
    pub playhead_time_sec: Option<f64>,
    #[prost(string, optional, tag = "6")]
    pub identifier: Option<String>,
}

#[derive(Clone, PartialEq, Message)]
pub struct CuepointInfo {
    #[prost(message, optional, tag = "1")]
    pub cuepoint: Option<Cuepoint>,
    /// GV `CuepointInfo.TrackType`: 1 audio, 2 video.
    #[prost(int32, optional, tag = "2")]
    pub track_type: Option<i32>,
    #[prost(int32, optional, tag = "3")]
    pub sequence_number: Option<i32>,
    #[prost(message, optional, tag = "4")]
    pub time_range: Option<TimeRange>,
}

#[derive(Clone, PartialEq, Message)]
pub struct CuepointList {
    #[prost(message, repeated, tag = "1")]
    pub ssap_infos: Vec<CuepointInfo>,
}

// ---------------------------------------------------------------------------
// Live stream parts
//
// Read field by field, not as `prost` messages: only numbers and whether a text field is there
// are kept, so the values of `broadcast_id` and `video_id` never leave the parser.
// ---------------------------------------------------------------------------

/// `LIVE_METADATA` (GV `sabr_live_metadata.proto`, commit 407a418c).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LiveMetadata {
    pub has_broadcast_id: bool,
    pub head_sequence_number: Option<i64>,
    pub head_time_ms: Option<i64>,
    pub wall_time_ms: Option<i64>,
    pub has_video_id: bool,
    pub post_live_dvr: Option<bool>,
    pub min_seekable_time_ticks: Option<i64>,
    pub min_seekable_timescale: Option<i64>,
    pub max_seekable_time_ticks: Option<i64>,
    pub max_seekable_timescale: Option<i64>,
}

/// `SABR_SEEK` (GV `sabr_seek.proto`): where the server moves the play position.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SabrSeek {
    pub seek_media_time: Option<i64>,
    pub seek_media_timescale: Option<i64>,
    pub seek_source: Option<i64>,
}

impl SabrSeek {
    /// The target in ms. None: no time, or no timescale.
    pub fn time_ms(&self) -> Option<i64> {
        let scale = i128::from(self.seek_media_timescale.filter(|s| *s > 0)?);
        i64::try_from(i128::from(self.seek_media_time?) * 1000 / scale).ok()
    }
}

/// The value of the varint field `n` among `fields`.
fn int_field(fields: &[(u32, &'static str, &[u8])], n: u32) -> Option<i64> {
    let (_, _, mut v) = *fields.iter().rev().find(|(m, t, _)| (*m, *t) == (n, "varint"))?;
    prost::encoding::decode_varint(&mut v).ok().map(|x| x as i64)
}

fn live_metadata(data: &[u8]) -> Option<LiveMetadata> {
    let f = wire_fields(data)?;
    let has = |n: u32| f.iter().any(|(m, _, _)| *m == n);
    let int = |n: u32| int_field(&f, n);
    Some(LiveMetadata {
        has_broadcast_id: has(1),
        head_sequence_number: int(3),
        head_time_ms: int(4),
        wall_time_ms: int(5),
        has_video_id: has(6),
        post_live_dvr: int(8).map(|v| v != 0),
        min_seekable_time_ticks: int(12),
        min_seekable_timescale: int(13),
        max_seekable_time_ticks: int(14),
        max_seekable_timescale: int(15),
    })
}

fn sabr_seek(data: &[u8]) -> Option<SabrSeek> {
    let f = wire_fields(data)?;
    Some(SabrSeek { seek_media_time: int_field(&f, 1), seek_media_timescale: int_field(&f, 2), seek_source: int_field(&f, 3) })
}

// ---------------------------------------------------------------------------
// Request
// ---------------------------------------------------------------------------

/// Encodes the SABR request body.
pub fn encode_request(req: &VideoPlaybackAbrRequest) -> Vec<u8> {
    req.encode_to_vec()
}

/// Decodes a SABR request body (used by tests and diagnostics).
pub fn decode_request(b: &[u8]) -> Result<VideoPlaybackAbrRequest> {
    decode(b, "VideoPlaybackAbrRequest")
}

fn decode<M: Message + Default>(b: &[u8], field: &'static str) -> Result<M> {
    M::decode(b).map_err(|e| ProtocolChanged::new(field, Cause::Decode(e.to_string())))
}

// ---------------------------------------------------------------------------
// Response
// ---------------------------------------------------------------------------

/// One server-inserted ad position from `CUEPOINT_LIST` (for Y-ADS).
///
/// The times follow GV `SabrStream.ts` (CUEPOINT_LIST case):
/// `start_ms = floor(start_ticks * 1000 / timescale - playhead_time_sec * 1000)`
/// with timescale 1000 when it is missing or 0, and
/// `duration_ms = round(total_duration_sec * 1000)`.
#[derive(Debug, Clone, PartialEq)]
pub struct AdCuepoint {
    pub identifier: String,
    /// `Cuepoint.CuepointEvent` number. A STOP (3) event ends the ad with
    /// this identifier; the caller decides what to do with it.
    pub event: i32,
    pub cuepoint_type: Option<i32>,
    pub track_type: Option<i32>,
    pub sequence_number: Option<i32>,
    pub start_ms: i64,
    pub duration_ms: i64,
}

/// The token of a `RELOAD_PLAYER_RESPONSE` part. `Debug` shows its length only.
#[derive(Clone, PartialEq, Eq)]
pub struct ReloadToken(pub String);

impl fmt::Debug for ReloadToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "<{} bytes>", self.0.len())
    }
}

/// A decoded UMP part.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    MediaHeader(MediaHeader),
    /// Segment bytes for the header with `header_id`. One segment can have
    /// many `Media` events.
    Media {
        header_id: u8,
        data: Vec<u8>,
    },
    MediaEnd {
        header_id: u8,
    },
    NextRequestPolicy(NextRequestPolicy),
    FormatInitializationMetadata(FormatInitializationMetadata),
    SabrRedirect(SabrRedirect),
    SabrError(SabrError),
    StreamProtectionStatus(StreamProtectionStatus),
    /// All cue points of one `CUEPOINT_LIST` part, in order, none removed.
    CuepointList(Vec<AdCuepoint>),
    /// `CUEPOINT_LIST` for a reader of a live stream ([`ResponseReader::live`]): `type` and
    /// `event` of each cue point, as they came (None: the field is not there).
    LiveCuepoints(Vec<(Option<i32>, Option<i32>)>),
    LiveMetadata(LiveMetadata),
    SabrSeek(SabrSeek),
    SabrContextUpdate(SabrContextUpdate),
    SabrContextSendingPolicy(SabrContextSendingPolicy),
    /// `RELOAD_PLAYER_RESPONSE`: the log line with the fields of the part (no content), and the
    /// token of field 1.1 for the new `player` request (decision 226). None: no usable token.
    ReloadPlayerResponse { line: String, token: Option<ReloadToken> },
    /// A part type that this module does not decode. Only the type and the
    /// size are kept.
    Skipped {
        kind: u32,
        size: usize,
    },
}

/// Parses a SABR response body into [`Event`]s.
#[derive(Default)]
pub struct ResponseReader {
    ump: UmpReader,
    /// Header ids from `MEDIA_HEADER` that have no `MEDIA_END` yet.
    open: HashSet<u8>,
    /// Parts received so far, by kind (for [`response_shape`]).
    kinds: BTreeMap<u32, u32>,
    live: bool,
}

impl ResponseReader {
    pub fn new() -> Self {
        Self::default()
    }

    /// A reader for a live stream: `CUEPOINT_LIST` comes as [`Event::LiveCuepoints`].
    pub fn live() -> Self {
        ResponseReader { live: true, ..Self::default() }
    }

    /// Adds a chunk of the response body and returns the events of the parts
    /// that are now complete.
    pub fn feed(&mut self, chunk: &[u8]) -> Result<Vec<Event>> {
        let parts = self.ump.feed(chunk)?;
        parts.into_iter().map(|p| self.event(p)).collect()
    }

    /// Call when the response body ends.
    pub fn finish(&self) -> Result<()> {
        self.ump.finish()
    }

    /// How many parts of each kind came, also the one that gave an error.
    pub fn kinds(&self) -> &BTreeMap<u32, u32> {
        &self.kinds
    }

    fn event(&mut self, p: Part) -> Result<Event> {
        *self.kinds.entry(p.kind).or_default() += 1;
        Ok(match p.kind {
            part::MEDIA_HEADER => {
                let h: MediaHeader = decode(&p.data, "MediaHeader")?;
                // proto3 encoders leave out a 0 value, so a missing id is 0.
                let id = h.header_id.unwrap_or(0);
                let id = u8::try_from(id).map_err(|_| {
                    ProtocolChanged::new("MediaHeader.header_id", Cause::Unknown(id.into()))
                })?;
                self.open.insert(id);
                Event::MediaHeader(h)
            }
            part::MEDIA => {
                let id = self.header_id(&p.data, "MEDIA.header_id")?;
                Event::Media {
                    header_id: id,
                    data: p.data[1..].to_vec(),
                }
            }
            part::MEDIA_END => {
                let id = self.header_id(&p.data, "MEDIA_END.header_id")?;
                self.open.remove(&id);
                Event::MediaEnd { header_id: id }
            }
            part::NEXT_REQUEST_POLICY => {
                Event::NextRequestPolicy(decode(&p.data, "NextRequestPolicy")?)
            }
            part::FORMAT_INITIALIZATION_METADATA => Event::FormatInitializationMetadata(decode(
                &p.data,
                "FormatInitializationMetadata",
            )?),
            part::SABR_REDIRECT => {
                let r: SabrRedirect = decode(&p.data, "SabrRedirect")?;
                if r.url.as_deref().unwrap_or("").is_empty() {
                    return Err(ProtocolChanged::new("SabrRedirect.url", Cause::Missing));
                }
                Event::SabrRedirect(r)
            }
            part::SABR_ERROR => Event::SabrError(decode(&p.data, "SabrError")?),
            part::STREAM_PROTECTION_STATUS => {
                let s: StreamProtectionStatus = decode(&p.data, "StreamProtectionStatus")?;
                // The caller must know whether it may continue. A new status
                // value means the protocol changed.
                if let Some(v) = s.status
                    && !(1..=3).contains(&v)
                {
                    return Err(ProtocolChanged::new(
                        "StreamProtectionStatus.status",
                        Cause::Unknown(v as u64),
                    ));
                }
                Event::StreamProtectionStatus(s)
            }
            part::CUEPOINT_LIST => {
                let l: CuepointList = decode(&p.data, "CuepointList")?;
                if self.live {
                    Event::LiveCuepoints(l.ssap_infos.iter().map(|i| i.cuepoint.as_ref().map_or((None, None), |c| (c.r#type, c.event))).collect())
                } else {
                    Event::CuepointList(cuepoints(&l)?)
                }
            }
            part::SABR_CONTEXT_UPDATE => {
                let u: SabrContextUpdate = decode(&p.data, "SabrContextUpdate")?;
                // Type and value length only: the value may hold account data.
                eprintln!(
                    "youtube_sabr: context update type {:?} scope {:?} value {} bytes send_by_default {:?} write_policy {:?}",
                    u.r#type,
                    u.scope,
                    u.value.as_ref().map_or(0, Vec::len),
                    u.send_by_default,
                    u.write_policy
                );
                Event::SabrContextUpdate(u)
            }
            part::SABR_CONTEXT_SENDING_POLICY => {
                Event::SabrContextSendingPolicy(decode(&p.data, "SabrContextSendingPolicy")?)
            }
            part::RELOAD_PLAYER_RESPONSE => {
                let line = reload_log(&p.data);
                eprintln!("{line}");
                Event::ReloadPlayerResponse { line, token: reload_token(&p.data) }
            }
            part::LIVE_METADATA if live_metadata(&p.data).is_some() => Event::LiveMetadata(live_metadata(&p.data).unwrap_or_default()),
            part::SABR_SEEK if sabr_seek(&p.data).is_some() => Event::SabrSeek(sabr_seek(&p.data).unwrap_or_default()),
            kind => {
                let name = if kind == part::SNACKBAR_MESSAGE { " SNACKBAR_MESSAGE" } else { "" };
                eprintln!(
                    "youtube_sabr: skip UMP part kind {kind}{name} ({} bytes)",
                    p.data.len()
                );
                Event::Skipped {
                    kind,
                    size: p.data.len(),
                }
            }
        })
    }

    /// The first byte of `MEDIA` and `MEDIA_END` is the header id
    /// (GV `SabrStream.ts`, `data.getUint8(0)`). It must belong to an open
    /// `MEDIA_HEADER`.
    fn header_id(&self, data: &[u8], field: &'static str) -> Result<u8> {
        let Some(&id) = data.first() else {
            return Err(ProtocolChanged::new(field, Cause::Length(0)));
        };
        if !self.open.contains(&id) {
            return Err(ProtocolChanged::new(field, Cause::Unknown(id.into())));
        }
        Ok(id)
    }
}

/// The top-level fields of a protobuf message: (number, wire type, value bytes). None: not a
/// valid message.
fn wire_fields(mut b: &[u8]) -> Option<Vec<(u32, &'static str, &[u8])>> {
    use prost::encoding::{decode_key, decode_varint, WireType};
    let mut out = Vec::new();
    while !b.is_empty() {
        let (n, wt) = decode_key(&mut b).ok()?;
        let (name, len) = match wt {
            WireType::Varint => {
                let mut rest = b;
                decode_varint(&mut rest).ok()?;
                ("varint", b.len() - rest.len())
            }
            WireType::SixtyFourBit => ("fixed64", 8),
            WireType::ThirtyTwoBit => ("fixed32", 4),
            WireType::LengthDelimited => ("bytes", usize::try_from(decode_varint(&mut b).ok()?).ok()?),
            WireType::StartGroup | WireType::EndGroup => return None,
        };
        let (value, rest) = b.split_at_checked(len)?;
        out.push((n, name, value));
        b = rest;
    }
    Some(out)
}

/// `1:170,5:1411,16:77/63`: the number and the value length in bytes of each field, in the
/// notation of `docs/qa/Y-ADS-OBS8.md` (the lengths of a repeated field are joined with `/`).
fn field_lens(message: &[u8]) -> String {
    let Some(fields) = wire_fields(message) else { return "?".into() };
    let mut lens = BTreeMap::<u32, Vec<String>>::new();
    for (n, _, v) in fields {
        lens.entry(n).or_default().push(v.len().to_string());
    }
    lens.iter().map(|(n, l)| format!("{n}:{}", l.join("/"))).collect::<Vec<_>>().join(",")
}

/// The first 8 hex digits of the SHA-256.
fn sha8(b: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    Sha256::digest(b).iter().take(4).map(|x| format!("{x:02x}")).collect()
}

/// The log lines of an encoded request, to compare it with the web client's (decision 228):
/// field numbers, lengths and hashes, never a value.
pub fn request_shape(serial: u64, url: &str, body: &[u8]) -> [String; 3] {
    let bytes_field = |n: u32| wire_fields(body).unwrap_or_default().into_iter().find(|(m, t, _)| (*m, *t) == (n, "bytes")).map(|(_, _, v)| v);
    [
        format!("sabr request #{serial} fields={}", field_lens(body)),
        format!("sabr request #{serial} streamer_context={}", bytes_field(19).map_or("-".into(), field_lens)),
        format!("sabr request #{serial} sha256 config={} url={}", bytes_field(5).map_or("-".into(), sha8), sha8(url.as_bytes())),
    ]
}

/// The log line of a response: `kind:count` of its parts.
pub fn response_shape(serial: u64, kinds: &BTreeMap<u32, u32>) -> String {
    format!("sabr response #{serial} parts={}", kinds.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(","))
}

/// The log line of a `RELOAD_PLAYER_RESPONSE` part: number, type and length in bytes of each
/// field, never a value (field 1.1 is a token). Only field 1 is opened, because GV
/// `reload_player_response.proto` says it is a message (`ReloadPlaybackParams`); any other
/// bytes field may be text, whose bytes must not be read as field numbers.
fn reload_log(data: &[u8]) -> String {
    let Some(top) = wire_fields(data) else {
        return format!("sabr reload_player_response fields=? (not a message, {} bytes)", data.len());
    };
    let (mut nums, mut detail) = (Vec::new(), Vec::new());
    let mut add = |n: String, t: &str, len: usize| {
        detail.push(format!("{n}:{t}:{len}"));
        nums.push(n);
    };
    for (n, t, v) in top {
        add(n.to_string(), t, v.len());
        if (n, t) == (1, "bytes") {
            for (m, t, v) in wire_fields(v).unwrap_or_default() {
                add(format!("1.{m}"), t, v.len());
            }
        }
    }
    format!("sabr reload_player_response fields={} detail={}", nums.join(","), detail.join(","))
}

/// Field 1.1 (`ReloadPlaybackParams.token`) of a `RELOAD_PLAYER_RESPONSE` part.
fn reload_token(data: &[u8]) -> Option<ReloadToken> {
    fn field1(b: &[u8]) -> Option<&[u8]> {
        wire_fields(b)?.into_iter().find(|(n, t, _)| (*n, *t) == (1, "bytes")).map(|(_, _, v)| v)
    }
    let token = std::str::from_utf8(field1(field1(data)?)?).ok()?;
    (!token.is_empty()).then(|| ReloadToken(token.to_string()))
}

fn cuepoints(l: &CuepointList) -> Result<Vec<AdCuepoint>> {
    l.ssap_infos
        .iter()
        .map(|info| {
            let Some(c) = &info.cuepoint else {
                return Err(ProtocolChanged::new(
                    "CuepointInfo.cuepoint",
                    Cause::Missing,
                ));
            };
            let Some(tr) = &info.time_range else {
                return Err(ProtocolChanged::new(
                    "CuepointInfo.time_range",
                    Cause::Missing,
                ));
            };
            let timescale = match tr.timescale {
                Some(t) if t > 0 => t as f64,
                _ => 1000.0,
            };
            let start_ticks = tr.start_ticks.unwrap_or(0) as f64;
            let playhead = c.playhead_time_sec.unwrap_or(0.0);
            let start_ms = (start_ticks * 1000.0 / timescale - playhead * 1000.0).floor() as i64;
            let duration_ms = (c.total_duration_sec.unwrap_or(0.0) * 1000.0).round() as i64;
            Ok(AdCuepoint {
                identifier: c.identifier.clone().unwrap_or_default(),
                event: c.event.unwrap_or(0),
                cuepoint_type: c.r#type,
                track_type: info.track_type,
                sequence_number: info.sequence_number,
                start_ms,
                duration_ms,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIXTURE: &[u8] = include_bytes!("../tests/fixtures/youtube/sabr_response.ump");

    /// Segment byte `i` in the fixture is `(i * 7 + seed) % 256`.
    fn pattern(len: usize, seed: usize) -> Vec<u8> {
        (0..len).map(|i| ((i * 7 + seed) % 256) as u8).collect()
    }

    fn parse_in_chunks(data: &[u8], chunk: usize) -> Result<Vec<Event>> {
        let mut r = ResponseReader::new();
        let mut out = Vec::new();
        for c in data.chunks(chunk) {
            out.extend(r.feed(c)?);
        }
        r.finish()?;
        Ok(out)
    }

    fn parts_in_chunks(data: &[u8], chunk: usize) -> Vec<Part> {
        let mut r = UmpReader::new();
        let mut out = Vec::new();
        for c in data.chunks(chunk) {
            out.extend(r.feed(c).unwrap());
        }
        r.finish().unwrap();
        out
    }

    // The values below are the ones that tests/fixtures/youtube/gen_sabr_fixture.py
    // writes.
    const COOKIE: &[u8] = b"synthetic-playback-cookie";

    #[test]
    fn fixture_parts_kind_and_size() {
        let parts = parts_in_chunks(FIXTURE, FIXTURE.len());
        let got: Vec<(u32, usize)> = parts.iter().map(|p| (p.kind, p.data.len())).collect();
        let want = vec![
            (58, 2),     // STREAM_PROTECTION_STATUS
            (42, 66),    // FORMAT_INITIALIZATION_METADATA
            (20, 44),    // MEDIA_HEADER (init segment, header id 0)
            (21, 301),   // MEDIA, 300 bytes
            (22, 1),     // MEDIA_END
            (20, 54),    // MEDIA_HEADER (segment 1, header id 1)
            (21, 20001), // MEDIA, 20000 bytes (3-byte size)
            (21, 5001),  // MEDIA, 5000 bytes
            (22, 1),     // MEDIA_END
            (300, 4),    // unknown kind, 2-byte type
            (57, 4),     // SABR_CONTEXT_UPDATE
            (69, 89),    // CUEPOINT_LIST
            (35, 48),    // NEXT_REQUEST_POLICY
            (43, 40),    // SABR_REDIRECT
            (44, 13),    // SABR_ERROR
        ];
        assert_eq!(got, want);
        // Every byte of the fixture belongs to one part.
        let mut again = Vec::new();
        for p in &parts {
            write_part(&mut again, p.kind, &p.data);
        }
        assert_eq!(again, FIXTURE);
    }

    #[test]
    fn fixture_events_content() {
        let ev = parse_in_chunks(FIXTURE, FIXTURE.len()).unwrap();
        assert_eq!(ev.len(), 15);
        assert_eq!(
            ev[0],
            Event::StreamProtectionStatus(StreamProtectionStatus {
                status: Some(1),
                max_retries: None
            })
        );
        let Event::FormatInitializationMetadata(m) = &ev[1] else {
            panic!("{:?}", ev[1])
        };
        assert_eq!(m.video_id.as_deref(), Some("synthVid001"));
        assert_eq!(m.format_id.as_ref().unwrap().itag, Some(248));
        assert_eq!(m.mime_type.as_deref(), Some("video/webm; codecs=\"vp9\""));
        assert_eq!(m.end_time_ms, Some(60_000));
        assert_eq!(m.end_segment_num, Some(12));
        assert_eq!(m.init_segment_range.as_ref().unwrap().start, Some(0));
        assert_eq!(m.init_segment_range.as_ref().unwrap().end, Some(299));

        let Event::MediaHeader(h) = &ev[2] else {
            panic!("{:?}", ev[2])
        };
        assert_eq!(h.header_id, None); // id 0 is left out on the wire
        assert_eq!(h.itag, Some(248));
        assert_eq!(h.is_initialization_segment, Some(true));
        assert_eq!(h.segment_length_bytes, Some(300));
        assert_eq!(
            h.format_id.as_ref().unwrap().last_modified,
            Some(1_700_000_000_000_000)
        );
        assert_eq!(
            ev[3],
            Event::Media {
                header_id: 0,
                data: pattern(300, 0)
            }
        );
        assert_eq!(ev[4], Event::MediaEnd { header_id: 0 });

        let Event::MediaHeader(h) = &ev[5] else {
            panic!("{:?}", ev[5])
        };
        assert_eq!(h.header_id, Some(1));
        assert_eq!(h.segment_num, Some(1));
        assert_eq!(h.start_ms, Some(0));
        assert_eq!(h.duration_ms, Some(5000));
        assert_eq!(h.segment_length_bytes, Some(25_000));
        assert_eq!(h.is_initialization_segment, Some(false));
        let seg = pattern(25_000, 1);
        assert_eq!(
            ev[6],
            Event::Media {
                header_id: 1,
                data: seg[..20_000].to_vec()
            }
        );
        assert_eq!(
            ev[7],
            Event::Media {
                header_id: 1,
                data: seg[20_000..].to_vec()
            }
        );
        assert_eq!(ev[8], Event::MediaEnd { header_id: 1 });

        assert_eq!(ev[9], Event::Skipped { kind: 300, size: 4 });
        assert_eq!(ev[10], Event::SabrContextUpdate(SabrContextUpdate { r#type: Some(1), scope: Some(4), ..Default::default() }));
        assert!(matches!(ev[11], Event::CuepointList(_)));

        let Event::NextRequestPolicy(n) = &ev[12] else {
            panic!("{:?}", ev[12])
        };
        assert_eq!(n.target_audio_readahead_ms, Some(15_000));
        assert_eq!(n.target_video_readahead_ms, Some(15_000));
        assert_eq!(n.backoff_time_ms, Some(0));
        assert_eq!(n.playback_cookie.as_deref(), Some(COOKIE));
        assert_eq!(n.video_id.as_deref(), Some("synthVid001"));

        let Event::SabrRedirect(r) = &ev[13] else {
            panic!("{:?}", ev[13])
        };
        assert_eq!(
            r.url.as_deref(),
            Some("https://redirect.invalid/videoplayback")
        );
        assert_eq!(
            ev[14],
            Event::SabrError(SabrError {
                r#type: Some("synthetic".into()),
                code: Some(2)
            })
        );
    }

    #[test]
    fn chunk_sizes_give_same_result() {
        let whole = parse_in_chunks(FIXTURE, FIXTURE.len()).unwrap();
        assert_eq!(parse_in_chunks(FIXTURE, 1).unwrap(), whole);
        assert_eq!(parse_in_chunks(FIXTURE, 7).unwrap(), whole);
        let parts = parts_in_chunks(FIXTURE, FIXTURE.len());
        assert_eq!(parts_in_chunks(FIXTURE, 1), parts);
        assert_eq!(parts_in_chunks(FIXTURE, 7), parts);
    }

    #[test]
    fn varint_forms() {
        // (value, bytes) pairs from GV UmpWriter.
        let cases: &[(u32, &[u8])] = &[
            (0, &[0x00]),
            (127, &[0x7f]),
            (128, &[0x80, 0x02]),
            (300, &[0xac, 0x04]),
            (16_383, &[0xbf, 0xff]),
            (16_384, &[0xc0, 0x00, 0x02]),
            (2_097_151, &[0xdf, 0xff, 0xff]),
            (2_097_152, &[0xe0, 0x00, 0x00, 0x02]),
            (268_435_455, &[0xef, 0xff, 0xff, 0xff]),
            (268_435_456, &[0xf0, 0x00, 0x00, 0x00, 0x10]),
            (u32::MAX, &[0xf0, 0xff, 0xff, 0xff, 0xff]),
        ];
        for &(v, b) in cases {
            let mut out = Vec::new();
            write_varint(&mut out, v);
            assert_eq!(out, b, "write {v}");
            assert_eq!(read_varint(b), Some((v, b.len())), "read {v}");
            assert_eq!(read_varint(&b[..b.len() - 1]), None, "short {v}");
        }
        // The 5-byte form also carries small values.
        assert_eq!(read_varint(&[0xf3, 5, 0, 0, 0]), Some((5, 5)));
    }

    fn err(data: &[u8]) -> ProtocolChanged {
        parse_in_chunks(data, data.len()).unwrap_err()
    }

    #[test]
    fn bad_length_is_error() {
        let mut d = Vec::new();
        write_varint(&mut d, part::MEDIA);
        write_varint(&mut d, (MAX_PART_SIZE + 1) as u32);
        d.extend([0; 16]);
        let e = err(&d);
        assert_eq!(e.field, "UMP.part_size");
        assert_eq!(e.cause, Cause::Length(MAX_PART_SIZE + 1));
        assert!(e.to_string().contains("UMP.part_size"), "{e}");

        // A MEDIA part needs at least the header id byte.
        let mut d = Vec::new();
        write_part(&mut d, part::MEDIA_HEADER, &[]);
        write_part(&mut d, part::MEDIA, &[]);
        let e = err(&d);
        assert_eq!(e.field, "MEDIA.header_id");
        assert_eq!(e.cause, Cause::Length(0));
    }

    #[test]
    fn unknown_required_kind_is_error() {
        // MEDIA for header id 5, but no MEDIA_HEADER announced it.
        let mut d = Vec::new();
        write_part(&mut d, part::MEDIA_HEADER, &[]);
        write_part(&mut d, part::MEDIA, &[5, 1, 2, 3]);
        let e = err(&d);
        assert_eq!(e.field, "MEDIA.header_id");
        assert_eq!(e.cause, Cause::Unknown(5));
        assert!(e.to_string().contains("MEDIA.header_id"), "{e}");

        // A stream protection status that this module does not know.
        let mut d = Vec::new();
        let s = StreamProtectionStatus {
            status: Some(9),
            max_retries: None,
        };
        write_part(&mut d, part::STREAM_PROTECTION_STATUS, &s.encode_to_vec());
        let e = err(&d);
        assert_eq!(e.field, "StreamProtectionStatus.status");
        assert_eq!(e.cause, Cause::Unknown(9));
    }

    #[test]
    fn truncated_is_error() {
        // Cut inside the last part's data.
        let e = err(&FIXTURE[..FIXTURE.len() - 3]);
        assert_eq!(e.field, "UMP.part_data");
        assert_eq!(e.cause, Cause::Truncated);
        // Cut inside a part header (a 3-byte size).
        let mut d = Vec::new();
        write_varint(&mut d, part::MEDIA);
        write_varint(&mut d, 20_001);
        let e = err(&d[..d.len() - 1]);
        assert_eq!(e.field, "UMP.part_header");
        assert_eq!(e.cause, Cause::Truncated);
        // The same cut, fed 1 byte at a time.
        assert_eq!(
            parse_in_chunks(&FIXTURE[..FIXTURE.len() - 3], 1)
                .unwrap_err()
                .field,
            "UMP.part_data"
        );
    }

    #[test]
    fn protobuf_decode_failure_names_field() {
        // Field 2 (video_id) with a length past the end of the part.
        let mut d = Vec::new();
        write_part(&mut d, part::MEDIA_HEADER, &[0x12, 0x40, b'a']);
        let e = err(&d);
        assert_eq!(e.field, "MediaHeader");
        assert!(matches!(e.cause, Cause::Decode(_)));
        assert!(e.to_string().contains("MediaHeader"), "{e}");
    }

    /// Decision 223: part 46 gives one line with field numbers, types and lengths, no content.
    #[test]
    fn reload_player_response_logs_fields_without_content() {
        // f1 { f1: "synthetic-reload-token" }, f2: 300 (varint), f3: "synthetic-text", f4: fixed32.
        let token = b"synthetic-reload-token";
        let mut body = vec![0x0a, token.len() as u8 + 2, 0x0a, token.len() as u8];
        body.extend_from_slice(token);
        body.extend_from_slice(&[0x10, 0xac, 0x02, 0x1a, 14]);
        body.extend_from_slice(b"synthetic-text");
        body.extend_from_slice(&[0x25, 1, 2, 3, 4]);
        let mut d = Vec::new();
        write_part(&mut d, part::RELOAD_PLAYER_RESPONSE, &body);
        write_part(&mut d, 47, &[1]);
        for chunk in [1, d.len()] {
            let ev = parse_in_chunks(&d, chunk).unwrap();
            let line = "sabr reload_player_response fields=1,1.1,2,3,4 detail=1:bytes:24,1.1:bytes:22,2:varint:2,3:bytes:14,4:fixed32:4";
            assert_eq!(ev, [Event::ReloadPlayerResponse { line: line.into(), token: Some(ReloadToken("synthetic-reload-token".into())) }, Event::Skipped { kind: 47, size: 1 }]);
            assert!(!format!("{ev:?}").contains("synthetic"));
        }
        // An empty part and bytes that are no message are not an error either.
        for no_token in [&b""[..], b"\x0a\x7fsecret", b"\x0a\x00", b"\x10\x01", b"\x0a\x02\x0a\x00"] {
            assert_eq!(reload_token(no_token), None);
        }
        assert_eq!(reload_log(&[]), "sabr reload_player_response fields= detail=");
        assert_eq!(reload_log(b"\x0a\x7fsecret"), "sabr reload_player_response fields=? (not a message, 8 bytes)");
    }

    #[test]
    fn unknown_kind_is_skipped() {
        let mut d = Vec::new();
        write_part(&mut d, 99, b"abc");
        write_part(&mut d, 1000, &[]);
        let h = MediaHeader {
            header_id: Some(3),
            itag: Some(140),
            ..Default::default()
        };
        write_part(&mut d, part::MEDIA_HEADER, &h.encode_to_vec());
        write_part(&mut d, 0, &[1]);
        write_part(&mut d, part::MEDIA, &[3, 9, 9]);
        write_part(&mut d, part::MEDIA_END, &[3]);
        let ev = parse_in_chunks(&d, 1).unwrap();
        assert_eq!(
            ev,
            vec![
                Event::Skipped { kind: 99, size: 3 },
                Event::Skipped {
                    kind: 1000,
                    size: 0
                },
                Event::MediaHeader(h),
                Event::Skipped { kind: 0, size: 1 },
                Event::Media {
                    header_id: 3,
                    data: vec![9, 9]
                },
                Event::MediaEnd { header_id: 3 },
            ]
        );
    }

    #[test]
    fn cuepoint_list_times() {
        let ev = parse_in_chunks(FIXTURE, FIXTURE.len()).unwrap();
        let Event::CuepointList(c) = &ev[11] else {
            panic!("{:?}", ev[11])
        };
        assert_eq!(
            c,
            &vec![
                AdCuepoint {
                    identifier: "ad-break-1".into(),
                    event: 1,
                    cuepoint_type: Some(1),
                    track_type: Some(2),
                    sequence_number: Some(4),
                    // 900000 ticks / 90000 Hz = 10000 ms, minus playhead 0.5 s
                    start_ms: 9_500,
                    duration_ms: 15_000,
                },
                AdCuepoint {
                    identifier: "ad-break-2".into(),
                    event: 3,
                    cuepoint_type: Some(1),
                    track_type: Some(1),
                    sequence_number: None,
                    // timescale missing: 1000. 30000 ticks = 30000 ms
                    start_ms: 30_000,
                    duration_ms: 6_500,
                },
            ]
        );
    }

    #[test]
    fn cuepoint_without_time_is_error() {
        let l = CuepointList {
            ssap_infos: vec![CuepointInfo {
                cuepoint: Some(Cuepoint {
                    identifier: Some("x".into()),
                    ..Default::default()
                }),
                ..Default::default()
            }],
        };
        let mut d = Vec::new();
        write_part(&mut d, part::CUEPOINT_LIST, &l.encode_to_vec());
        let e = err(&d);
        assert_eq!(e.field, "CuepointInfo.time_range");
        assert_eq!(e.cause, Cause::Missing);
    }

    fn sample_request() -> VideoPlaybackAbrRequest {
        let fmt = |itag| FormatId {
            itag: Some(itag),
            last_modified: Some(1_700_000_000_000_000),
            xtags: Some(String::new()),
        };
        VideoPlaybackAbrRequest {
            client_abr_state: Some(ClientAbrState {
                player_time_ms: Some(12_345),
                client_viewport_width: Some(1920),
                client_viewport_height: Some(1080),
                bandwidth_estimate_bytes_per_sec: Some(2_500_000),
                playback_rate: Some(1.0),
                enabled_track_types_bitfield: Some(0),
                drc_enabled: Some(false),
                audio_track_id: Some("en.4".into()),
                ..Default::default()
            }),
            initialization_format_ids: vec![fmt(248), fmt(251)],
            buffered_ranges: vec![BufferedRange {
                format_id: fmt(248),
                start_time_ms: 0,
                duration_ms: 10_000,
                start_segment_index: 1,
                end_segment_index: 2,
                time_range: Some(TimeRange {
                    start_ticks: Some(0),
                    duration_ticks: Some(900_000),
                    timescale: Some(90_000),
                }),
            }],
            video_playback_ustreamer_config: Some(b"synthetic-ustreamer-config".to_vec()),
            selected_audio_format_ids: vec![fmt(251)],
            selected_video_format_ids: vec![fmt(248)],
            streamer_context: Some(StreamerContext {
                client_info: Some(ClientInfo {
                    hl: Some("zh-TW".into()),
                    client_name: Some(1),
                    client_version: Some("2.20261201.00.00".into()),
                    os_name: Some("X11".into()),
                    ..Default::default()
                }),
                po_token: Some(b"synthetic-po-token".to_vec()),
                playback_cookie: Some(COOKIE.to_vec()),
                sabr_contexts: vec![SabrContext { r#type: Some(7), value: Some(b"synthetic-context-value".to_vec()) }],
                unsent_sabr_contexts: vec![3, 9],
            }),
        }
    }

    /// Decision 228: the lines have numbers, lengths and hashes, and no value.
    #[test]
    fn shapes_have_no_values() {
        const URL: &str = "https://synthetic.example/videoplayback?sig=synthetic-sig&id=synthetic-id";
        let mut req = sample_request();
        req.client_abr_state = Some(ClientAbrState { player_time_ms: Some(12_345), ..Default::default() });
        let lines = request_shape(3, URL, &encode_request(&req));
        // The hashes are the ones of `printf %s <text> | sha256sum`.
        assert_eq!(lines, [
            "sabr request #3 fields=1:4,2:14/14,3:37,5:26,16:14,17:14,19:117",
            "sabr request #3 streamer_context=1:35,2:18,3:25,5:27,6:1/1",
            "sabr request #3 sha256 config=ce62c275 url=e1463321",
        ]);
        let mut d = Vec::new();
        write_part(&mut d, 47, b"synthetic-part");
        write_part(&mut d, part::SABR_CONTEXT_UPDATE, &upd(5, b"synthetic-context", true, 1).encode_to_vec());
        write_part(&mut d, 47, b"synthetic-part");
        let mut r = ResponseReader::new();
        r.feed(&d).unwrap();
        let response = response_shape(3, r.kinds());
        assert_eq!(response, "sabr response #3 parts=47:2,57:1");
        let all = lines.join("\n") + &response;
        for secret in ["synthetic", "videoplayback", "sig", "2.2026", "12345"] {
            assert!(!all.contains(secret), "{secret} in {all}");
        }
        assert_eq!(request_shape(1, URL, &[])[1], "sabr request #1 streamer_context=-");
        assert_eq!(request_shape(1, URL, b"\x0a\x7fsecret")[0], "sabr request #1 fields=?");
    }

    fn upd(t: i32, v: &[u8], send: bool, wp: i32) -> SabrContextUpdate {
        SabrContextUpdate { r#type: Some(t), scope: Some(4), value: Some(v.to_vec()), send_by_default: Some(send), write_policy: Some(wp) }
    }

    /// GV `SabrStream.ts` 754-797 and 958-967.
    #[test]
    fn contexts_follow_the_gv_send_rules() {
        let mut c = SabrContexts::default();
        assert_eq!(c.prepare(), (vec![], vec![]));
        c.update(upd(1, b"a", true, 1));
        c.update(upd(2, b"b", false, 1));
        // No value, no type: ignored.
        c.update(upd(3, b"", true, 1));
        c.update(SabrContextUpdate { value: Some(b"x".to_vec()), ..Default::default() });
        let (sent, unsent) = c.prepare();
        assert_eq!(sent, vec![SabrContext { r#type: Some(1), value: Some(b"a".to_vec()) }]);
        assert_eq!(unsent, vec![2]);
        // KEEP_EXISTING does not replace; OVERWRITE does.
        c.update(upd(1, b"new", true, 2));
        assert_eq!(c.prepare().0[0].value.as_deref(), Some(&b"a"[..]));
        c.update(upd(1, b"new", true, 1));
        assert_eq!(c.prepare().0[0].value.as_deref(), Some(&b"new"[..]));
        // Policy: start sends type 2, stop keeps 1 but unsent, discard forgets 2.
        c.policy(&SabrContextSendingPolicy { start_policy: vec![2], stop_policy: vec![1], discard_policy: vec![] });
        let (sent, unsent) = c.prepare();
        assert_eq!((sent.iter().map(|x| x.r#type).collect::<Vec<_>>(), unsent), (vec![Some(2)], vec![1]));
        c.policy(&SabrContextSendingPolicy { discard_policy: vec![2], ..Default::default() });
        assert_eq!(c.prepare(), (vec![], vec![1]));
        c.clear();
        assert_eq!(c.prepare(), (vec![], vec![]));
    }

    #[test]
    fn context_parts_decode_and_hide_the_value() {
        let u = upd(7, b"secret-context-value", true, 1);
        let mut out = Vec::new();
        write_part(&mut out, part::SABR_CONTEXT_UPDATE, &u.encode_to_vec());
        let p = SabrContextSendingPolicy { start_policy: vec![7], stop_policy: vec![], discard_policy: vec![8] };
        write_part(&mut out, part::SABR_CONTEXT_SENDING_POLICY, &p.encode_to_vec());
        write_part(&mut out, part::SNACKBAR_MESSAGE, b"text");
        let ev = parse_in_chunks(&out, out.len()).unwrap();
        assert_eq!(ev, vec![Event::SabrContextUpdate(u), Event::SabrContextSendingPolicy(p), Event::Skipped { kind: 67, size: 4 }]);
        let s = format!("{ev:?}");
        assert!(!s.contains("secret-context-value") && s.contains("value: <20 bytes>"), "{s}");
    }

    #[test]
    fn request_carries_the_contexts_in_fields_5_and_6() {
        let req = sample_request();
        let sc = decode_request(&encode_request(&req)).unwrap().streamer_context.unwrap();
        assert_eq!(sc.sabr_contexts[0].r#type, Some(7));
        assert_eq!(sc.unsent_sabr_contexts, vec![3, 9]);
        let raw = StreamerContext { sabr_contexts: vec![SabrContext { r#type: Some(7), value: Some(vec![1]) }], unsent_sabr_contexts: vec![3, 9], ..Default::default() }.encode_to_vec();
        // Field 5 (tag 0x2a), then field 6 not packed (tag 0x30 twice).
        assert_eq!(raw, [0x2a, 5, 0x08, 7, 0x12, 1, 1, 0x30, 3, 0x30, 9]);
    }

    #[test]
    fn request_round_trip() {
        let req = sample_request();
        let b = encode_request(&req);
        assert_eq!(decode_request(&b).unwrap(), req);
        // Field 1 (ClientAbrState) is first, field 19 (StreamerContext) is
        // the last top-level field.
        assert_eq!(b[0], 0x0a);
    }

    #[test]
    fn debug_hides_secret_values() {
        let req = sample_request();
        let s = format!("{req:?}");
        for secret in [
            "synthetic-ustreamer-config",
            "synthetic-po-token",
            "synthetic-playback-cookie",
        ] {
            let bytes = format!("{:?}", secret.as_bytes());
            assert!(
                !s.contains(secret) && !s.contains(&bytes[1..bytes.len() - 1]),
                "{s}"
            );
        }
        assert!(
            s.contains("video_playback_ustreamer_config: <26 bytes>"),
            "{s}"
        );
        assert!(s.contains("po_token: <18 bytes>"), "{s}");
        assert!(s.contains("playback_cookie: <25 bytes>"), "{s}");
        assert!(!s.contains("synthetic-context-value") && s.contains("value: <23 bytes>"), "{s}");

        let ev = parse_in_chunks(FIXTURE, FIXTURE.len()).unwrap();
        let s = format!("{ev:?}");
        assert!(!s.contains("synthetic-playback-cookie"), "{s}");
        assert!(!s.contains("redirect.invalid"), "{s}");
        assert!(s.contains("playback_cookie: <25 bytes>"), "{s}");
    }

    /// Every field of every message in proto/youtube/sabr.proto has a struct
    /// field with the same name and number here, and the other way round.
    #[test]
    fn structs_match_proto_file() {
        use std::collections::BTreeMap;
        let proto = include_str!("../proto/youtube/sabr.proto");
        let src = include_str!("youtube_sabr.rs");
        let src = &src[..src.find("#[cfg(test)]").unwrap()];

        let msg_re = regex::Regex::new(r"^\s*message (\w+) \{").unwrap();
        let field_re =
            regex::Regex::new(r"^\s*(?:optional|required|repeated) [\w.]+ (\w+) = (\d+);").unwrap();
        let mut want: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        let mut stack: Vec<String> = Vec::new();
        for line in proto.lines() {
            let line = line.split("//").next().unwrap();
            if let Some(c) = msg_re.captures(line) {
                stack.push(c[1].to_string());
                want.entry(c[1].to_string()).or_default();
            } else if line.contains("enum ") && line.contains('{') {
                stack.push(String::new());
            } else if let Some(c) = field_re.captures(line) {
                let m = stack.last().unwrap().clone();
                want.get_mut(&m)
                    .unwrap()
                    .push((c[1].to_string(), c[2].to_string()));
            } else if line.trim() == "}" {
                stack.pop();
            }
        }

        let struct_re = regex::Regex::new(r"pub struct (\w+) \{").unwrap();
        let tag_re = regex::Regex::new(r#"tag = "(\d+)"\)\]\s*pub (?:r#)?(\w+):"#).unwrap();
        let mut got: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
        for c in struct_re.captures_iter(src) {
            let start = c.get(0).unwrap().end();
            let body = &src[start..start + src[start..].find("\n}").unwrap()];
            let fields: Vec<_> = tag_re
                .captures_iter(body)
                .map(|f| (f[2].to_string(), f[1].to_string()))
                .collect();
            if !fields.is_empty() {
                got.insert(c[1].to_string(), fields);
            }
        }
        assert_eq!(got, want);
    }
}
