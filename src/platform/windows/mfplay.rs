//! Path B player (X1-windows-mfprobe, REQ-XPL-031, lead decisions 55, 148): Windows only.
//!
//! - Media Engine (`IMFMediaEngine`) with the system's MSE (`IMFMediaSourceExtension`): this
//!   process appends the encrypted fMP4 segments as they come from the server, unchanged.
//! - DRM: the Media Engine's EME (`IMFMediaEngineClassFactory3::CreateMediaKeySystemAccess`,
//!   `IMFMediaKeys2`, `IMFMediaEngineEME::SetMediaKeys`) with the system's PlayReady, key system
//!   `com.microsoft.playready.recommendation.3000` first, else
//!   `com.microsoft.playready.recommendation` (decision 148).
//! - Picture: the Media Engine's own swap chain (`EnableWindowlessSwapchainMode`). This process
//!   only takes its handle and gives it to DirectComposition; it never reads the picture.
//!
//! Hard limits (REQ-XPL-032): no frame copy out of the engine, no source reader, no decryptor output to
//! this process. Audio is decrypted, decoded and played by the protected pipeline: no PCM here,
//! no `cpal`. One temporary key session (`MF_MEDIAKEYSESSION_TYPE_TEMPORARY`), no offline
//! license. Challenge and license only go through ([`mfdash::license_request`],
//! [`mfdash::post_license`], `Update`): never written to a file, the log has their lengths.
//! Output protection: the window is given as `MF_MEDIA_ENGINE_OPM_HWND`; no HDCP level is set.

use super::mfdash::{self, Level, Manifest, Track};
use super::mfmedia::{self, Msg};
use anyhow::{anyhow, bail, Context, Result};
use std::cell::{Cell, RefCell};
use eframe::egui::{CursorIcon, Modifiers};
use std::collections::VecDeque;
use std::mem::ManuallyDrop;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{ERROR_CLASS_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, LRESULT, POINT, PROPERTYKEY, RECT, S_OK, WPARAM};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, MonitorFromWindow};
use windows::Win32::Graphics::Direct3D::{D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_10_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1};
use windows::Win32::Graphics::Direct3D11::{D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CREATE_DEVICE_VIDEO_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device, ID3D11Multithread};
use windows::Win32::Graphics::DirectComposition::{DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::StructuredStorage::{InitPropVariantFromUInt32Vector, PROPVARIANT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemAlloc};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Variant::{VT_BSTR, VT_UNKNOWN, VT_VARIANT, VT_VECTOR};
use windows::Win32::UI::Shell::PropertiesSystem::{IPropertyStore, PSCreateMemoryPropertyStore};
use windows::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, ReleaseCapture, SetCapture, TrackMouseEvent, TME_LEAVE, TRACKMOUSEEVENT, VK_CONTROL, VK_MENU, VK_SHIFT};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{BOOL, BSTR, GUID, IUnknown, Interface, OutRef, PCWSTR, Ref, implement, w};

/// Probe options (`omniplay mfprobe`).
#[derive(Clone, Debug)]
pub struct Options {
    /// Run time in seconds; then the probe ends with exit code 0.
    pub secs: u64,
    /// Only this level (`--sl`); `None`: SL3000, else SL2000.
    pub level: Option<Level>,
    /// `--no-audio` (diagnostic): no audio source buffer, no audio download. The key system
    /// configuration stays the same.
    pub no_audio: bool,
    /// `--license-sl` (diagnostic): the `sl` of the license URL only; `None`: the level of the
    /// key system.
    pub license_sl: Option<Level>,
}

/// When the size line is printed: 10 s of playback (REQ-XPL-031).
const SIZE_AFTER: Duration = Duration::from_secs(10);
/// Seconds of media buffered ahead of the play position before the next append.
const AHEAD: f64 = 20.0;
/// Seconds a source buffer keeps before the play position after a seek (DEF-WIN-APPEND-QUOTA).
const SEEK_BACK: f64 = 30.0;
/// Internal URL the engine extension answers with the MSE source.
const MSE_URL: &str = "omniplay-mse:probe";

// mfmediaengine.h: the EME configuration keys (`PID_FIRST_USABLE` is 2). The `windows` crate
// does not have them.
const fn pkey(fmtid: u128, pid: u32) -> PROPERTYKEY {
    PROPERTYKEY { fmtid: GUID::from_u128(fmtid), pid: 2 + pid }
}
const MF_EME_INITDATATYPES: PROPERTYKEY = pkey(0x497d231b_4eb9_4df0_b474_b9afeb0adf38, 1);
const MF_EME_DISTINCTIVEID: PROPERTYKEY = pkey(0x7dc9c4a5_12be_497e_8bff_9b60b2dc5845, 2);
const MF_EME_PERSISTEDSTATE: PROPERTYKEY = pkey(0x5d4df6ae_9af1_4e3d_955b_0e4bd22fedf0, 3);
const MF_EME_AUDIOCAPABILITIES: PROPERTYKEY = pkey(0x980fbb84_297d_4ea7_895f_bcf28a462881, 4);
const MF_EME_VIDEOCAPABILITIES: PROPERTYKEY = pkey(0xb172f83d_30dd_4c10_8006_ed53da4d3bdb, 5);
const MF_EME_SESSIONTYPES: PROPERTYKEY = pkey(0x7623384f_00f5_4376_8698_3458db030ed5, 7);
const MF_EME_ROBUSTNESS: PROPERTYKEY = pkey(0x9d3d2b9e_7023_4944_a8f5_ecca52a46990, 1);
const MF_EME_CONTENTTYPE: PROPERTYKEY = pkey(0x289fb1fc_d9c4_4cc7_b2be_972b0e9b283a, 2);
const MF_EME_CDM_STOREPATH: PROPERTYKEY = pkey(0xf795841e_99f9_44d7_afc0_d309c04c94ab, 2);

fn hr(what: &str, e: windows::core::Error) -> anyhow::Error {
    anyhow!("{what}: code={}", mfdash::hresult_code(e.code().0))
}

/// What the Media Foundation threads report to the probe loop.
enum Ev {
    Engine(u32, usize, u32),
    SourceOpen,
    SourceClose,
    BufferError(usize, i32),
    /// The key message and its `MF_MEDIAKEYSESSION_MESSAGETYPE` (`None`: the callback without one).
    KeyMessage(Vec<u8>, Option<i32>),
    KeyStatus,
    KeyError(u16, u32),
    Encrypted(usize),
    /// The license request thread: the license, or the error code.
    License(std::result::Result<Vec<u8>, String>),
    /// A downloaded segment of track 0 (video) or 1 (audio); `None`: the track has no more.
    Segment(usize, Option<Vec<u8>>),
    Fatal(String),
}

// ---------------------------------------------------------------- COM callbacks

#[implement(IMFMediaEngineNotify)]
struct EngineNotify(Sender<Ev>);

impl IMFMediaEngineNotify_Impl for EngineNotify_Impl {
    fn EventNotify(&self, event: u32, param1: usize, param2: u32) -> windows::core::Result<()> {
        let _ = self.0.send(Ev::Engine(event, param1, param2));
        Ok(())
    }
}

#[implement(IMFMediaEngineEMENotify)]
struct EmeNotify(Sender<Ev>);

impl IMFMediaEngineEMENotify_Impl for EmeNotify_Impl {
    fn Encrypted(&self, _data: *const u8, cb: u32, _kind: &BSTR) {
        // Only the length: the session already has the init data of the init segment.
        let _ = self.0.send(Ev::Encrypted(cb as usize));
    }
    fn WaitingForKey(&self) {}
}

#[implement(IMFMediaSourceExtensionNotify)]
struct MseNotify(Sender<Ev>);

impl IMFMediaSourceExtensionNotify_Impl for MseNotify_Impl {
    fn OnSourceOpen(&self) {
        let _ = self.0.send(Ev::SourceOpen);
    }
    fn OnSourceEnded(&self) {}
    fn OnSourceClose(&self) {
        let _ = self.0.send(Ev::SourceClose);
    }
}

#[implement(IMFSourceBufferNotify)]
struct BufferNotify(usize, Sender<Ev>);

impl IMFSourceBufferNotify_Impl for BufferNotify_Impl {
    fn OnUpdateStart(&self) {}
    fn OnAbort(&self) {}
    fn OnError(&self, hr: windows::core::HRESULT) {
        let _ = self.1.send(Ev::BufferError(self.0, hr.0));
    }
    fn OnUpdate(&self) {}
    fn OnUpdateEnd(&self) {}
}

#[implement(IMFMediaKeySessionNotify2)]
struct SessionNotify(Sender<Ev>);

impl IMFMediaKeySessionNotify_Impl for SessionNotify_Impl {
    fn KeyMessage(&self, _url: &BSTR, message: *const u8, cb: u32) {
        self.message(message, cb, None);
    }
    fn KeyAdded(&self) {
        let _ = self.0.send(Ev::KeyStatus);
    }
    fn KeyError(&self, code: u16, systemcode: u32) {
        let _ = self.0.send(Ev::KeyError(code, systemcode));
    }
}

impl IMFMediaKeySessionNotify2_Impl for SessionNotify_Impl {
    fn KeyMessage2(&self, kind: MF_MEDIAKEYSESSION_MESSAGETYPE, _url: &BSTR, message: *const u8, cb: u32) {
        self.message(message, cb, Some(kind.0));
    }
    fn KeyStatusChange(&self) {
        let _ = self.0.send(Ev::KeyStatus);
    }
}

impl SessionNotify_Impl {
    fn message(&self, message: *const u8, cb: u32, kind: Option<i32>) {
        let bytes = if message.is_null() {
            Vec::new()
        } else {
            // SAFETY: the session passes `cb` readable bytes at `message` for this call.
            unsafe { std::slice::from_raw_parts(message, cb as usize) }.to_vec()
        };
        let _ = self.0.send(Ev::KeyMessage(bytes, kind));
    }
}

/// Gives the engine the MSE source for [`MSE_URL`].
#[implement(IMFMediaEngineExtension)]
struct MseExtension(IUnknown);

impl IMFMediaEngineExtension_Impl for MseExtension_Impl {
    fn CanPlayType(&self, _audio: BOOL, _mime: &BSTR) -> windows::core::Result<MF_MEDIA_ENGINE_CANPLAY> {
        Ok(MF_MEDIA_ENGINE_CANPLAY_NOT_SUPPORTED)
    }

    fn BeginCreateObject(
        &self,
        url: &BSTR,
        _stream: Ref<IMFByteStream>,
        kind: MF_OBJECT_TYPE,
        cookie: OutRef<IUnknown>,
        callback: Ref<IMFAsyncCallback>,
        state: Ref<IUnknown>,
    ) -> windows::core::Result<()> {
        let _ = cookie.write(None);
        if kind != MF_OBJECT_MEDIASOURCE || *url != MSE_URL {
            return Err(MF_E_UNSUPPORTED_SCHEME.into());
        }
        // SAFETY: a new async result with the MSE source and the engine's callback.
        unsafe {
            let r = MFCreateAsyncResult(&self.0, callback.as_ref(), state.as_ref())?;
            r.SetStatus(S_OK)?;
            MFInvokeCallback(&r)
        }
    }

    fn CancelObjectCreation(&self, _cookie: Ref<IUnknown>) -> windows::core::Result<()> {
        Ok(())
    }

    fn EndCreateObject(&self, result: Ref<IMFAsyncResult>) -> windows::core::Result<IUnknown> {
        let r = result.ok()?;
        // SAFETY: queries on the live result created above.
        unsafe {
            r.GetStatus()?;
            r.GetObject()
        }
    }
}

// ---------------------------------------------------------------- EME configuration

struct Props(IPropertyStore);

impl Props {
    fn new() -> Result<Props> {
        let mut p = std::ptr::null_mut();
        // SAFETY: an out pointer for the requested interface, owned by the wrapper on success.
        unsafe {
            PSCreateMemoryPropertyStore(&IPropertyStore::IID, &mut p).map_err(|e| hr("PSCreateMemoryPropertyStore", e))?;
            Ok(Props(IPropertyStore::from_raw(p)))
        }
    }

    fn set(&self, k: &PROPERTYKEY, v: &PROPVARIANT) -> Result<()> {
        // SAFETY: the store copies the value; `v` is freed by its Drop.
        unsafe { self.0.SetValue(k, v) }.map_err(|e| hr("IPropertyStore::SetValue", e))
    }

    fn set_str(&self, k: &PROPERTYKEY, s: &str) -> Result<()> {
        self.set(k, &PROPVARIANT::from(BSTR::from(s)))
    }

    fn set_u32(&self, k: &PROPERTYKEY, n: u32) -> Result<()> {
        self.set(k, &PROPVARIANT::from(n))
    }

    fn set_u32s(&self, k: &PROPERTYKEY, n: &[u32]) -> Result<()> {
        // SAFETY: a new vector copied from `n`.
        let v = unsafe { InitPropVariantFromUInt32Vector(Some(n)) }.map_err(|e| hr("InitPropVariantFromUInt32Vector", e))?;
        self.set(k, &v)
    }

    /// `VT_VECTOR | VT_BSTR`: the type the system's PlayReady takes for the init data types.
    fn set_bstrs(&self, k: &PROPERTYKEY, items: &[&str]) -> Result<()> {
        let mut v = PROPVARIANT::default();
        // SAFETY: CoTaskMem space for the BSTRs, each written once; the PROPVARIANT owns the
        // vector after, and PropVariantClear (Drop) frees each BSTR and the vector.
        unsafe {
            let p = CoTaskMemAlloc(std::mem::size_of::<BSTR>() * items.len()) as *mut BSTR;
            if p.is_null() {
                bail!("CoTaskMemAlloc");
            }
            for (i, s) in items.iter().enumerate() {
                std::ptr::write(p.add(i), BSTR::from(*s));
            }
            let inner = &mut *v.Anonymous.Anonymous;
            inner.vt = VT_VECTOR | VT_BSTR;
            inner.Anonymous.cabstr.cElems = items.len() as u32;
            inner.Anonymous.cabstr.pElems = p;
        }
        self.set(k, &v)
    }

    /// `VT_VECTOR | VT_VARIANT` of `VT_UNKNOWN` property stores (the EME capabilities).
    fn set_stores(&self, k: &PROPERTYKEY, items: &[Props]) -> Result<()> {
        let mut v = PROPVARIANT::default();
        // SAFETY: CoTaskMem space for the elements, each written once with its own reference;
        // the PROPVARIANT owns them after (PropVariantClear releases each one).
        unsafe {
            let p = CoTaskMemAlloc(std::mem::size_of::<PROPVARIANT>() * items.len().max(1)) as *mut PROPVARIANT;
            if p.is_null() {
                bail!("CoTaskMemAlloc");
            }
            for (i, s) in items.iter().enumerate() {
                let mut e = PROPVARIANT::default();
                let inner = &mut *e.Anonymous.Anonymous;
                inner.vt = VT_UNKNOWN;
                inner.Anonymous.punkVal = ManuallyDrop::new(Some(s.0.cast::<IUnknown>().map_err(|e| hr("IPropertyStore as IUnknown", e))?));
                std::ptr::write(p.add(i), e);
            }
            let inner = &mut *v.Anonymous.Anonymous;
            inner.vt = VT_VECTOR | VT_VARIANT;
            inner.Anonymous.capropvar.cElems = items.len() as u32;
            inner.Anonymous.capropvar.pElems = p;
        }
        self.set(k, &v)
    }
}

/// One EME configuration: `cenc` init data, temporary sessions only, the video (and audio)
/// type with the robustness of `level`.
fn configuration(level: Level, m: &Media, audio: bool) -> Result<Props> {
    let c = Props::new()?;
    c.set_bstrs(&MF_EME_INITDATATYPES, &["cenc"])?;
    c.set_u32(&MF_EME_DISTINCTIVEID, MF_MEDIAKEYS_REQUIREMENT_OPTIONAL.0 as u32)?;
    c.set_u32(&MF_EME_PERSISTEDSTATE, MF_MEDIAKEYS_REQUIREMENT_OPTIONAL.0 as u32)?;
    c.set_u32s(&MF_EME_SESSIONTYPES, &[MF_MEDIAKEYSESSION_TYPE_TEMPORARY.0 as u32])?;
    let cap = |mime: &str| -> Result<Props> {
        let p = Props::new()?;
        p.set_str(&MF_EME_CONTENTTYPE, mime)?;
        p.set_str(&MF_EME_ROBUSTNESS, level.robustness())?;
        Ok(p)
    };
    c.set_stores(&MF_EME_VIDEOCAPABILITIES, &[cap(&m.video)?])?;
    if let (true, Some(a)) = (audio, &m.audio) {
        c.set_stores(&MF_EME_AUDIOCAPABILITIES, &[cap(a)?])?;
    }
    Ok(c)
}

/// The media keys of the first level the system gives (decision 148), and that level.
pub(super) fn media_keys(levels: &[Level], m: &Media) -> Result<(IMFMediaKeys2, Level)> {
    // SAFETY: COM activation of the class factory.
    let f3: IMFMediaEngineClassFactory3 = unsafe { CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER) }
        .map_err(|e| hr("IMFMediaEngineClassFactory3", e))?;
    let store = crate::platform::data_home().join("omniplay").join("playready");
    std::fs::create_dir_all(&store).with_context(|| format!("PlayReady store directory {}", store.display()))?;
    let mut last = anyhow!("no level");
    for &level in levels {
        let configs = [Some(configuration(level, m, true)?.0), Some(configuration(level, m, false)?.0)];
        // SAFETY: the configuration array lives across the call.
        let access = match unsafe { f3.CreateMediaKeySystemAccess(&BSTR::from(level.key_system()), &configs) } {
            Ok(a) => a,
            Err(e) => {
                eprintln!("[mfplay] key system {} not available code={}", level.key_system(), mfdash::hresult_code(e.code().0));
                last = hr("CreateMediaKeySystemAccess", e);
                continue;
            }
        };
        let props = Props::new()?;
        props.set_str(&MF_EME_CDM_STOREPATH, &store.to_string_lossy())?;
        // SAFETY: a plain call with a live property store.
        match unsafe { access.CreateMediaKeys(&props.0) } {
            Ok(k) => {
                eprintln!("[mfplay] key system {} robustness={}", level.key_system(), level.robustness());
                return Ok((k, level));
            }
            Err(e) => {
                eprintln!("[mfplay] key system {} keys failed code={}", level.key_system(), mfdash::hresult_code(e.code().0));
                last = hr("CreateMediaKeys", e);
            }
        }
    }
    Err(last)
}

// ---------------------------------------------------------------- window, device, composition

// Of the window of this thread (1 player per thread).
thread_local! {
    static CLOSED: Cell<bool> = const { Cell::new(false) };
    static RESIZED: Cell<bool> = const { Cell::new(false) };
    /// Keyboard, mouse and focus messages for the UI layer.
    static INPUT: RefCell<Vec<Msg>> = const { RefCell::new(Vec::new()) };
    /// The cursor the UI layer asks for.
    static CURSOR: Cell<CursorIcon> = const { Cell::new(CursorIcon::Default) };
}

fn modifiers() -> Modifiers {
    // SAFETY: the key state of this thread's input queue.
    let down = |vk: u16| unsafe { GetKeyState(i32::from(vk)) } < 0;
    let ctrl = down(VK_CONTROL.0);
    Modifiers { alt: down(VK_MENU.0), ctrl, shift: down(VK_SHIFT.0), mac_cmd: false, command: ctrl }
}

extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_SIZE {
        RESIZED.set(true);
    }
    if msg == WM_GETMINMAXINFO {
        // SAFETY: queries on our window; `lp` points at the MINMAXINFO of this message.
        unsafe {
            let dpi = GetDpiForWindow(hwnd);
            let (w, h) = mfmedia::min_client(dpi);
            let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
            // Full screen (`WS_POPUP`) has no frame: the style of now says so.
            let style = WINDOW_STYLE(GetWindowLongPtrW(hwnd, GWL_STYLE) as u32);
            let _ = AdjustWindowRectExForDpi(&mut r, style, false, WS_EX_NOREDIRECTIONBITMAP, dpi);
            (*(lp.0 as *mut MINMAXINFO)).ptMinTrackSize = POINT { x: r.right - r.left, y: r.bottom - r.top };
        }
        return LRESULT(0);
    }
    if matches!(msg, WM_KEYDOWN | WM_KEYUP | WM_SYSKEYDOWN | WM_SYSKEYUP | WM_SETFOCUS | WM_KILLFOCUS | WM_MOUSEMOVE | WM_MOUSEWHEEL)
        || matches!(msg, WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN | WM_RBUTTONUP | WM_MBUTTONDOWN | WM_MBUTTONUP | mfmedia::WM_MOUSELEAVE)
    {
        INPUT.with_borrow_mut(|q| q.push(Msg { msg, wparam: wp.0, lparam: lp.0, modifiers: modifiers() }));
    }
    // The capture keeps a drag (progress bar, volume) going outside the window; the leave
    // message ends the hover.
    // SAFETY: capture and leave tracking of our window.
    unsafe {
        match msg {
            WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN => {
                SetCapture(hwnd);
            }
            WM_LBUTTONUP | WM_RBUTTONUP | WM_MBUTTONUP => {
                let _ = ReleaseCapture();
            }
            WM_MOUSEMOVE => {
                let mut t = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                let _ = TrackMouseEvent(&mut t);
            }
            // Low word of `lp`: the part of the window under the pointer.
            WM_SETCURSOR if (lp.0 & 0xFFFF) as u32 == HTCLIENT => {
                SetCursor(cursor(CURSOR.get()));
                return LRESULT(1);
            }
            _ => {}
        }
    }
    if msg == WM_DESTROY {
        CLOSED.set(true);
        // SAFETY: posts WM_QUIT to this thread's queue.
        unsafe { PostQuitMessage(0) };
        return LRESULT(0);
    }
    // SAFETY: default handling of a message of our window.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

/// The system cursor of `c`; `None` hides it.
fn cursor(c: CursorIcon) -> Option<HCURSOR> {
    let id = match c {
        CursorIcon::None => return None,
        CursorIcon::PointingHand => IDC_HAND,
        CursorIcon::ResizeHorizontal => IDC_SIZEWE,
        _ => IDC_ARROW,
    };
    // SAFETY: a system cursor.
    unsafe { LoadCursorW(None, id) }.ok()
}

/// A window for the video, sized to `w`x`h` (client area), with no redirection bitmap: only
/// DirectComposition draws into it.
fn create_window(w: i32, h: i32, title: &str) -> Result<HWND> {
    let title: Vec<u16> = title.encode_utf16().chain([0]).collect();
    // SAFETY: Win32 window class and window creation with static strings.
    unsafe {
        let inst = GetModuleHandleW(None).map_err(|e| hr("GetModuleHandleW", e))?;
        let class = w!("omniplay-mfprobe");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wndproc),
            hInstance: inst.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            ..Default::default()
        };
        // A second player of this process finds the class of the first one.
        if RegisterClassW(&wc) == 0 && GetLastError() != ERROR_CLASS_ALREADY_EXISTS {
            bail!("RegisterClassW failed");
        }
        let mut r = RECT { left: 0, top: 0, right: w, bottom: h };
        let _ = AdjustWindowRectEx(&mut r, WS_OVERLAPPEDWINDOW, false, WS_EX_NOREDIRECTIONBITMAP);
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            class,
            PCWSTR(title.as_ptr()),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            r.right - r.left,
            r.bottom - r.top,
            None,
            None,
            Some(inst.into()),
            None,
        )
        .map_err(|e| hr("CreateWindowExW", e))?;
        Ok(hwnd)
    }
}

fn client_rect(hwnd: HWND) -> RECT {
    let mut r = RECT::default();
    // SAFETY: our live window and an out RECT.
    let _ = unsafe { GetClientRect(hwnd, &mut r) };
    r
}

fn d3d_device() -> Result<ID3D11Device> {
    let levels: [D3D_FEATURE_LEVEL; 4] = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0];
    let mut dev = None;
    // SAFETY: device creation with out pointers we own.
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            Default::default(),
            D3D11_CREATE_DEVICE_VIDEO_SUPPORT | D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            None,
        )
        .map_err(|e| hr("D3D11CreateDevice", e))?;
    }
    let dev = dev.context("D3D11CreateDevice: no device")?;
    // Media Foundation uses the device from its own threads.
    if let Ok(mt) = dev.cast::<ID3D11Multithread>() {
        // SAFETY: a plain call on the live device.
        unsafe {
            let _ = mt.SetMultithreadProtected(true);
        }
    }
    Ok(dev)
}

/// The DirectComposition tree: window target, a root visual, under it the visual that shows
/// the engine's swap chain and above that the UI layer (`mfoverlay`, X1-windows-ui).
struct Composition {
    device: IDCompositionDevice,
    _target: IDCompositionTarget,
    visual: IDCompositionVisual,
    ui: IDCompositionVisual,
    _root: IDCompositionVisual,
    /// The swap chain handle the visual shows (owned by the engine).
    shown: Option<isize>,
}

impl Composition {
    fn new(d3d: &ID3D11Device, hwnd: HWND) -> Result<Composition> {
        let dxgi: IDXGIDevice = d3d.cast().map_err(|e| hr("IDXGIDevice", e))?;
        // SAFETY: DirectComposition calls on live objects of this thread.
        unsafe {
            let device: IDCompositionDevice = DCompositionCreateDevice(&dxgi).map_err(|e| hr("DCompositionCreateDevice", e))?;
            let target = device.CreateTargetForHwnd(hwnd, true).map_err(|e| hr("CreateTargetForHwnd", e))?;
            let root = device.CreateVisual().map_err(|e| hr("CreateVisual", e))?;
            let visual = device.CreateVisual().map_err(|e| hr("CreateVisual", e))?;
            let ui = device.CreateVisual().map_err(|e| hr("CreateVisual", e))?;
            root.AddVisual(&visual, false, None).map_err(|e| hr("AddVisual", e))?;
            // Above the video.
            root.AddVisual(&ui, true, &visual).map_err(|e| hr("AddVisual", e))?;
            target.SetRoot(&root).map_err(|e| hr("SetRoot", e))?;
            device.Commit().map_err(|e| hr("Commit", e))?;
            Ok(Composition { device, _target: target, visual, ui, _root: root, shown: None })
        }
    }

    /// Show the swap chain `h` (its handle only; the content stays in the engine).
    fn show(&mut self, h: HANDLE) -> Result<()> {
        if h.is_invalid() || self.shown == Some(h.0 as isize) {
            return Ok(());
        }
        // SAFETY: DirectComposition opens the engine's surface handle; no pixel is read here.
        unsafe {
            let surface = self.device.CreateSurfaceFromHandle(h).map_err(|e| hr("CreateSurfaceFromHandle", e))?;
            self.visual.SetContent(&surface).map_err(|e| hr("SetContent", e))?;
            self.device.Commit().map_err(|e| hr("Commit", e))?;
        }
        self.shown = Some(h.0 as isize);
        eprintln!("[mfplay] swapchain shown");
        Ok(())
    }
}

// ---------------------------------------------------------------- the player

/// What the engine is told about the streams.
#[derive(Clone, Debug)]
pub(super) struct Media {
    /// MSE types, for example `video/mp4; codecs="avc1.640028"`.
    pub video: String,
    pub audio: Option<String>,
    pub width: u32,
    pub height: u32,
    /// Seconds.
    pub duration: f64,
}

/// One MSE source buffer and the segments waiting for it.
struct Feed {
    sb: IMFSourceBuffer,
    queue: VecDeque<Vec<u8>>,
    done: bool,
    appended: usize,
}

/// End of the buffered range that holds `t`, in seconds (0 when none).
fn buffered_end(sb: &IMFSourceBuffer, t: f64) -> f64 {
    // SAFETY: queries on a live source buffer and its range object.
    unsafe {
        let Ok(r) = sb.GetBuffered() else { return 0.0 };
        let mut end = 0.0;
        for i in 0..r.GetLength() {
            if let (Ok(a), Ok(b)) = (r.GetStart(i), r.GetEnd(i))
                && a <= t + 0.5
                && b > end
            {
                end = b;
            }
        }
        end
    }
}

/// Remove from `sb` all media but the range that holds `t` from `back` s before it
/// ([`mfdash::stale_spans`]). One remove runs at a time: the first span goes now, the other at
/// the next trim.
fn remove_stale(sb: &IMFSourceBuffer, t: f64, back: f64, duration: f64, clear_if_none: bool) {
    if !(duration.is_finite() && duration > 0.0) {
        return;
    }
    // SAFETY: queries and a remove on a live source buffer and its range object.
    unsafe {
        let Ok(r) = sb.GetBuffered() else { return };
        let ranges = (0..r.GetLength()).filter_map(|k| Some((r.GetStart(k).ok()?, r.GetEnd(k).ok()?)));
        if let Some(&(a, b)) = mfdash::stale_spans(ranges, t, back, duration, clear_if_none).first() {
            eprintln!("[mfplay] remove {a:.1}-{b:.1} s (position {t:.1})");
            let _ = sb.Remove(a, b);
        }
    }
}

/// Where a download thread puts the segments of track 0 (video) or 1 (audio).
#[derive(Clone)]
pub(super) struct Sink(Sender<Ev>);

impl Sink {
    /// `None`: the track has no more. False: the player is gone.
    pub fn segment(&self, idx: usize, data: Option<Vec<u8>>) -> bool {
        self.0.send(Ev::Segment(idx, data)).is_ok()
    }

    pub fn fail(&self, what: String) {
        let _ = self.0.send(Ev::Fatal(what));
    }
}

/// What 1 [`Player::step`] gives its caller.
pub(super) enum Out {
    Nothing,
    /// The session's key message (the challenge) and its type, as [`Ev::KeyMessage`].
    Challenge(Vec<u8>, Option<i32>),
    /// The answer of the test probe's license thread.
    License(std::result::Result<Vec<u8>, String>),
    /// The user closed the window.
    Closed,
}

/// COM and Media Foundation start-up for this thread and process.
pub(super) fn startup() -> Result<()> {
    // SAFETY: the two start-up calls, once per probe run.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().map_err(|e| hr("CoInitializeEx", e))?;
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(|e| hr("MFStartup", e))?;
    }
    Ok(())
}

/// Window, Media Engine, MSE and the key session. Drop closes the session, shuts the engine
/// down and closes the window. No MFShutdown: the process ends after it.
pub(super) struct Player {
    media: Media,
    session: IMFMediaKeySession2,
    hwnd: HWND,
    comp: Composition,
    engine: IMFMediaEngine,
    ex: IMFMediaEngineEx,
    mse: IMFMediaSourceExtension,
    tx: Sender<Ev>,
    rx: Receiver<Ev>,
    feeds: [Option<Feed>; 2],
    pending: [VecDeque<Option<Vec<u8>>>; 2],
    /// The audio switch of each source buffer (the video one stays idle).
    switch: [mfmedia::Switch; 2],
    playing_since: Option<Instant>,
    size_done: bool,
    eos: bool,
    ended: bool,
    /// Window style and rectangle from before full screen.
    windowed: Option<(isize, RECT)>,
    /// The position to start at, set once the engine has the metadata.
    start_at: Option<f64>,
    /// Counts of the appended audio segments ([`Player::audio_stats`]).
    audio: mfdash::AudioStats,
    // Kept alive for the engine.
    _keys: IMFMediaKeys2,
    _manager: IMFDXGIDeviceManager,
}

impl Player {
    /// A temporary key session (REQ-XPL-032) with the init data `pssh`, and the engine with
    /// its MSE source. The challenge comes as [`Out::Challenge`]. `pssh` `None` (clear test
    /// content): no request is made, so no challenge comes.
    pub fn new(keys: IMFMediaKeys2, media: Media, pssh: Option<&[u8]>, title: &str) -> Result<Player> {
        CLOSED.set(false);
        INPUT.with_borrow_mut(Vec::clear);
        CURSOR.set(CursorIcon::Default);
        let (tx, rx) = channel::<Ev>();
        let session_notify: IMFMediaKeySessionNotify2 = SessionNotify(tx.clone()).into();
        // SAFETY: a temporary session; the keys keep their reference to the notify.
        let session = unsafe { keys.CreateSession2(MF_MEDIAKEYSESSION_TYPE_TEMPORARY, &session_notify) }.map_err(|e| hr("CreateSession2", e))?;

        let (w, h) = if media.width > 0 { (media.width.min(1280) as i32, (media.height * media.width.min(1280) / media.width) as i32) } else { (1280, 720) };
        let hwnd = create_window(w, h.max(1), title)?;
        let d3d = d3d_device()?;
        let comp = Composition::new(&d3d, hwnd)?;
        let mut token = 0u32;
        let mut manager = None;
        // SAFETY: DXGI device manager for the engine, reset to our device.
        let manager = unsafe {
            MFCreateDXGIDeviceManager(&mut token, &mut manager).map_err(|e| hr("MFCreateDXGIDeviceManager", e))?;
            let manager = manager.context("MFCreateDXGIDeviceManager: none")?;
            manager.ResetDevice(&d3d, token).map_err(|e| hr("ResetDevice", e))?;
            manager
        };
    // SAFETY: COM activation of the class factory.
    let factory: IMFMediaEngineClassFactory = unsafe { CoCreateInstance(&CLSID_MFMediaEngineClassFactory, None, CLSCTX_INPROC_SERVER) }.map_err(|e| hr("IMFMediaEngineClassFactory", e))?;
    let fx: IMFMediaEngineClassFactoryEx = factory.cast().map_err(|e| hr("IMFMediaEngineClassFactoryEx", e))?;
    let mse_notify: IMFMediaSourceExtensionNotify = MseNotify(tx.clone()).into();
    let mse: IMFMediaSourceExtension = {
        let mut a = None;
        // SAFETY: attribute store with the MSE callback; the MSE keeps its reference.
        unsafe {
            MFCreateAttributes(&mut a, 1).map_err(|e| hr("MFCreateAttributes", e))?;
            let a = a.context("MFCreateAttributes: none")?;
            a.SetUnknown(&MF_MSE_CALLBACK, &mse_notify).map_err(|e| hr("MF_MSE_CALLBACK", e))?;
            fx.CreateMediaSourceExtension(0, &a).map_err(|e| hr("CreateMediaSourceExtension", e))?
        }
    };
    let extension: IMFMediaEngineExtension = MseExtension(mse.cast().map_err(|e| hr("MSE as IUnknown", e))?).into();
    let engine_notify: IMFMediaEngineNotify = EngineNotify(tx.clone()).into();
    let eme_notify: IMFMediaEngineEMENotify = EmeNotify(tx.clone()).into();
    let engine: IMFMediaEngine = {
        let mut a = None;
        // SAFETY: the engine's creation attributes; each keeps its reference.
        unsafe {
            MFCreateAttributes(&mut a, 9).map_err(|e| hr("MFCreateAttributes", e))?;
            let a = a.context("MFCreateAttributes: none")?;
            a.SetUnknown(&MF_MEDIA_ENGINE_CALLBACK, &engine_notify).map_err(|e| hr("MF_MEDIA_ENGINE_CALLBACK", e))?;
            a.SetUnknown(&MF_MEDIA_ENGINE_DXGI_MANAGER, &manager).map_err(|e| hr("MF_MEDIA_ENGINE_DXGI_MANAGER", e))?;
            a.SetUINT32(&MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM.0 as u32).map_err(|e| hr("MF_MEDIA_ENGINE_VIDEO_OUTPUT_FORMAT", e))?;
            a.SetUnknown(&MF_MEDIA_ENGINE_EME_CALLBACK, &eme_notify).map_err(|e| hr("MF_MEDIA_ENGINE_EME_CALLBACK", e))?;
            a.SetUnknown(&MF_MEDIA_ENGINE_EXTENSION, &extension).map_err(|e| hr("MF_MEDIA_ENGINE_EXTENSION", e))?;
            a.SetUINT32(&MF_MEDIA_ENGINE_CONTENT_PROTECTION_FLAGS, MF_MEDIA_ENGINE_ENABLE_PROTECTED_CONTENT.0 as u32)
                .map_err(|e| hr("MF_MEDIA_ENGINE_CONTENT_PROTECTION_FLAGS", e))?;
            a.SetGUID(&MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE, &MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE_IE_EDGE)
                .map_err(|e| hr("MF_MEDIA_ENGINE_BROWSER_COMPATIBILITY_MODE", e))?;
            // Output protection (HDCP) is bound to this window; no level is asked for here.
            a.SetUINT64(&MF_MEDIA_ENGINE_OPM_HWND, hwnd.0 as usize as u64).map_err(|e| hr("MF_MEDIA_ENGINE_OPM_HWND", e))?;
            factory.CreateInstance(0, &a).map_err(|e| hr("IMFMediaEngineClassFactory::CreateInstance", e))?
        }
    };
    let ex: IMFMediaEngineEx = engine.cast().map_err(|e| hr("IMFMediaEngineEx", e))?;
    let eme: IMFMediaEngineEME = engine.cast().map_err(|e| hr("IMFMediaEngineEME", e))?;
    let keys1: IMFMediaKeys = keys.cast().map_err(|e| hr("IMFMediaKeys", e))?;
    // SAFETY: calls on the live engine before its source.
    unsafe {
        eme.SetMediaKeys(&keys1).map_err(|e| hr("SetMediaKeys", e))?;
        engine.SetSource(&BSTR::from(MSE_URL)).map_err(|e| hr("SetSource", e))?;
        // The challenge: the session's KeyMessage.
        if let Some(pssh) = pssh {
            session.GenerateRequest(&BSTR::from("cenc"), pssh).map_err(|e| hr("GenerateRequest", e))?;
        }
    }


        Ok(Player {
            media,
            session,
            hwnd,
            comp,
            engine,
            ex,
            mse,
            tx,
            rx,
            feeds: [None, None],
            pending: [VecDeque::new(), VecDeque::new()],
            switch: Default::default(),
            playing_since: None,
            size_done: false,
            eos: false,
            ended: false,
            windowed: None,
            start_at: None,
            audio: mfdash::AudioStats::default(),
            _keys: keys,
            _manager: manager,
        })
    }

    pub fn sink(&self) -> Sink {
        Sink(self.tx.clone())
    }

    /// The `drmSessionId` of the license and release requests.
    pub fn session_id(&self) -> Result<String> {
        // SAFETY: a new string from the live session.
        let id = unsafe { self.session.SessionId() }.map_err(|e| hr("SessionId", e))?;
        Ok(id.to_string())
    }

    /// Give the license to the session. Err: the error code.
    pub fn update(&self, license: &[u8]) -> std::result::Result<(), String> {
        // SAFETY: the session copies the license.
        unsafe { self.session.Update(license) }.map_err(|e| mfdash::hresult_code(e.code().0))
    }

    /// How long the engine has been playing.
    pub fn played(&self) -> Option<Duration> {
        self.playing_since.map(|p| p.elapsed())
    }

    /// The size line was printed (10 s of playback).
    pub fn size_done(&self) -> bool {
        self.size_done
    }

    /// 1 round: window messages, at most 1 event (15 ms wait), the appends, the size line.
    pub fn step(&mut self) -> Result<Out> {
        // Window messages.
        // SAFETY: the message pump of this thread's window.
        unsafe {
            let mut msg = MSG::default();
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        if RESIZED.take() {
            self.fit();
        }
        if CLOSED.get() {
            eprintln!("[mfplay] window closed");
            return Ok(Out::Closed);
        }
        let mut out = Out::Nothing;
        match self.rx.recv_timeout(Duration::from_millis(15)) {
            Ok(Ev::KeyMessage(msg, kind)) => out = Out::Challenge(msg, kind),
            Ok(Ev::License(r)) => out = Out::License(r),
            Ok(Ev::KeyStatus) => eprintln!("[mfplay] key status changed"),
            Ok(Ev::KeyError(code, sys)) => {
                let code = format!("{}/{}", code, mfdash::hresult_code(sys as i32));
                eprintln!("{}", mfdash::line_license_error(&code));
                // The HRESULT tells a lost hardware context (`nfsession::hardware_reset`).
                bail!("key error code={}", mfdash::hresult_code(sys as i32));
            }
            Ok(Ev::Encrypted(n)) => eprintln!("[mfplay] encrypted init data len={n}"),
            Ok(Ev::SourceOpen) => self.source_open()?,
            Ok(Ev::SourceClose) => eprintln!("[mfplay] source closed"),
            Ok(Ev::Segment(i, data)) => match (self.feeds[i].as_mut(), data) {
                (Some(f), Some(d)) => f.queue.push_back(d),
                (Some(f), None) => f.done = true,
                (None, d) => self.pending[i].push_back(d),
            },
            Ok(Ev::BufferError(i, code)) => bail!("source buffer {i} error code={}", mfdash::hresult_code(code)),
            Ok(Ev::Engine(event, p1, p2)) => self.engine_event(MF_MEDIA_ENGINE_EVENT(event as i32), p1, p2)?,
            Ok(Ev::Fatal(s)) => bail!(s),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => bail!("event channel closed"),
        }
        self.append()?;
        self.size_line();
        Ok(out)
    }

    fn source_open(&mut self) -> Result<()> {
        eprintln!("[mfplay] source open");
        let mimes = [Some(self.media.video.clone()), self.media.audio.clone()];
        for (i, mime) in mimes.into_iter().enumerate() {
            let Some(mime) = mime else { continue };
            let notify: IMFSourceBufferNotify = BufferNotify(i, self.tx.clone()).into();
            // SAFETY: calls on the live MSE; the buffer keeps its reference to the notify.
            let sb = unsafe {
                if !self.mse.IsTypeSupported(&BSTR::from(mime.as_str())).as_bool() {
                    bail!("MSE does not take {mime}");
                }
                self.mse.AddSourceBuffer(&BSTR::from(mime.as_str()), &notify).map_err(|e| hr("AddSourceBuffer", e))?
            };
            let done = self.pending[i].iter().any(Option::is_none);
            self.feeds[i] = Some(Feed { sb, queue: self.pending[i].drain(..).flatten().collect(), done, appended: 0 });
        }
        // SAFETY: plain calls on the live MSE and engine.
        unsafe {
            let _ = self.mse.SetDuration(self.media.duration);
            let _ = self.engine.Play();
        }
        Ok(())
    }

    fn engine_event(&mut self, e: MF_MEDIA_ENGINE_EVENT, p1: usize, p2: u32) -> Result<()> {
        if e == MF_MEDIA_ENGINE_EVENT_ERROR {
            bail!("engine error {} code={}", p1, mfdash::hresult_code(p2 as i32));
        }
        if e == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA || e == MF_MEDIA_ENGINE_EVENT_FORMATCHANGE || e == MF_MEDIA_ENGINE_EVENT_FIRSTFRAMEREADY {
            let r = client_rect(self.hwnd);
            // SAFETY: the engine's own swap chain: enable, size, take its handle.
            let h = unsafe {
                self.ex.EnableWindowlessSwapchainMode(true).map_err(|e| hr("EnableWindowlessSwapchainMode", e))?;
                let _ = self.ex.UpdateVideoStream(None, Some(&r), None);
                self.ex.GetVideoSwapchainHandle()
            };
            match h {
                Ok(h) => self.comp.show(h)?,
                Err(e) => eprintln!("[mfplay] no swapchain yet code={}", mfdash::hresult_code(e.code().0)),
            }
        }
        if e == MF_MEDIA_ENGINE_EVENT_LOADEDMETADATA && let Some(t) = self.start_at.take() {
            // SAFETY: a plain call on the live engine.
            unsafe { self.engine.SetCurrentTime(t) }.map_err(|e| hr("SetCurrentTime", e))?;
        }
        if e == MF_MEDIA_ENGINE_EVENT_PLAYING && self.playing_since.is_none() {
            eprintln!("[mfplay] playing");
            self.playing_since = Some(Instant::now());
        }
        if e == MF_MEDIA_ENGINE_EVENT_ENDED {
            eprintln!("[mfplay] ended");
            self.ended = true;
        }
        Ok(())
    }

    /// One segment per free buffer while less than AHEAD s are buffered.
    fn append(&mut self) -> Result<()> {
        // SAFETY: queries and appends on live source buffers; Append copies the bytes.
        let now = unsafe { self.engine.GetCurrentTime() };
        for (i, f) in self.feeds.iter_mut().enumerate() {
            let Some(f) = f else { continue };
            let updating = unsafe { f.sb.GetUpdating() }.as_bool();
            match self.switch[i].turn(updating, Instant::now()) {
                mfmedia::Turn::Wait => continue,
                mfmedia::Turn::Stuck => {
                    let s = mfmedia::UPDATE_LIMIT.as_secs();
                    eprintln!("[mfplay] audio switch: track {i} still updating after {s} s");
                    bail!("audio switch: source buffer updating for {s} s");
                }
                mfmedia::Turn::Remove => {
                    // SAFETY: a remove on a live source buffer that is not updating.
                    unsafe { f.sb.Remove(0.0, self.media.duration) }.map_err(|e| hr("SourceBuffer::Remove", e))?;
                    eprintln!("[mfplay] audio source buffer cleared");
                    continue;
                }
                mfmedia::Turn::Init(d) => {
                    if let Err(e) = unsafe { f.sb.Append(d) } {
                        bail!("Append track {i} code={}", mfdash::hresult_code(e.code().0));
                    }
                    f.appended += 1;
                    self.audio.appended(d);
                    continue;
                }
                mfmedia::Turn::Media => {}
            }
            if f.appended > 0 && buffered_end(&f.sb, now) > now + AHEAD {
                continue;
            }
            if let Some(d) = f.queue.pop_front() {
                if let Err(e) = unsafe { f.sb.Append(&d) } {
                    bail!("Append track {i} code={}", mfdash::hresult_code(e.code().0));
                }
                f.appended += 1;
                if i == 1 {
                    self.audio.appended(&d);
                }
            }
        }
        let n_tracks = if self.media.audio.is_some() { 2 } else { 1 };
        let all_done = self.feeds.iter().take(n_tracks).all(|f| f.as_ref().is_some_and(|f| f.done && f.queue.is_empty()));
        if all_done && !self.switch.iter().any(mfmedia::Switch::pending) && !self.eos && self.feeds.iter().flatten().all(|f| !unsafe { f.sb.GetUpdating() }.as_bool()) {
            // SAFETY: plain call on the live MSE.
            let _ = unsafe { self.mse.SetEndOfStream(MF_MSE_ERROR_NOERROR) };
            self.eos = true;
        }
        Ok(())
    }

    fn size_line(&mut self) {
        if !self.size_done && self.played().is_some_and(|p| p >= SIZE_AFTER) {
            let (mut cx, mut cy) = (0u32, 0u32);
            // SAFETY: out values of the live engine.
            let _ = unsafe { self.engine.GetNativeVideoSize(Some(&mut cx), Some(&mut cy)) };
            eprintln!("{}", mfdash::line_size(cx, cy));
            self.size_done = true;
        }
    }
}

/// Interactive playback (`mfbrowse`): the probe does not use these.
impl Player {
    /// Post the license request of the key message `msg` to the test server, on a thread; the
    /// answer comes as [`Out::License`].
    pub(super) fn request_license(&self, msg: &[u8], url: String) -> Result<()> {
        eprintln!("{}", mfdash::line_len("challenge", msg.len()));
        let (body, headers) = match mfdash::license_request(msg) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{}", mfdash::line_license_error("key-message"));
                return Err(e);
            }
        };
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let r = mfdash::post_license(&mfdash::agent(), &url, &body, &headers);
            let _ = tx.send(Ev::License(r));
        });
        Ok(())
    }

    /// Start at `t` seconds: call before the first segments, then push those from `t` on.
    pub(super) fn start_at(&mut self, t: f64) {
        self.start_at = (t > 0.0).then_some(t);
    }

    pub(super) fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// The keyboard, mouse and focus messages since the last call.
    pub(super) fn input(&self) -> Vec<Msg> {
        INPUT.with_borrow_mut(std::mem::take)
    }

    /// The visual above the video, for the UI layer's swap chain.
    pub(super) fn ui_visual(&self) -> *mut std::ffi::c_void {
        self.comp.ui.as_raw()
    }

    pub(super) fn commit(&self) -> Result<()> {
        // SAFETY: a plain call on the live composition device.
        unsafe { self.comp.device.Commit() }.map_err(|e| hr("Commit", e))
    }

    pub(super) fn client_size(&self) -> (u32, u32) {
        let r = client_rect(self.hwnd);
        (r.right.max(0) as u32, r.bottom.max(0) as u32)
    }

    pub(super) fn pixels_per_point(&self) -> f32 {
        // SAFETY: a query on our window.
        (unsafe { GetDpiForWindow(self.hwnd) } as f32 / 96.0).max(1.0)
    }

    pub(super) fn is_focused(&self) -> bool {
        // SAFETY: a query on the focus of this thread.
        unsafe { GetFocus() == self.hwnd }
    }

    pub(super) fn is_maximized(&self) -> bool {
        // SAFETY: a query on our window.
        unsafe { IsZoomed(self.hwnd) }.as_bool()
    }

    pub(super) fn set_cursor(&self, c: CursorIcon) {
        if CURSOR.replace(c) != c {
            // SAFETY: the pointer position is set again to make Windows ask for the cursor.
            unsafe {
                let mut p = Default::default();
                if GetCursorPos(&mut p).is_ok() && WindowFromPoint(p) == self.hwnd {
                    SetCursor(cursor(c));
                }
            }
        }
    }

    /// As the close button of the window.
    pub(super) fn close_window(&self) {
        // SAFETY: a message to our own window.
        let _ = unsafe { PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }

    /// Move the window with the held button, as a drag of its title bar.
    pub(super) fn drag_window(&self) {
        // SAFETY: our own window; the call returns when the button is released.
        unsafe {
            let _ = ReleaseCapture();
            SendMessageW(self.hwnd, WM_NCLBUTTONDOWN, Some(WPARAM(HTCAPTION as usize)), Some(LPARAM(0)));
        }
    }

    /// The engine's own volume, 0.0 to 1.0; the system volume is not changed.
    pub(super) fn set_volume(&self, v: f64) {
        // SAFETY: a plain call on the live engine.
        if let Err(e) = unsafe { self.engine.SetVolume(v) } {
            eprintln!("[mfplay] volume failed code={}", mfdash::hresult_code(e.code().0));
        }
    }

    pub(super) fn set_rate(&self, rate: f64) {
        // SAFETY: plain calls on the live engine.
        unsafe {
            let _ = self.engine.SetDefaultPlaybackRate(rate);
            if let Err(e) = self.engine.SetPlaybackRate(rate) {
                eprintln!("[mfplay] rate failed code={}", mfdash::hresult_code(e.code().0));
            }
        }
    }

    /// The size of the picture, once the engine plays it into the video visual.
    pub(super) fn picture(&self) -> Option<(u32, u32)> {
        self.playing_since?;
        self.comp.shown?;
        let (mut cx, mut cy) = (0u32, 0u32);
        // SAFETY: out values of the live engine.
        unsafe { self.engine.GetNativeVideoSize(Some(&mut cx), Some(&mut cy)) }.ok()?;
        (cx > 0 && cy > 0).then_some((cx, cy))
    }

    /// The end of what both tracks have from the play position on.
    pub(super) fn buffered(&self) -> Option<f64> {
        let now = self.time();
        self.feeds.iter().flatten().map(|f| buffered_end(&f.sb, now)).reduce(f64::min).filter(|e| *e > 0.0)
    }

    /// Take another audio stream of the same codec from the play position on: drop what is
    /// queued and buffered of the old one; the caller then gives the init segment of the new
    /// one ([`Player::push_init`]) and pushes its segments. The remove waits for an update
    /// under way ([`mfmedia::Switch`], in `append`). Another codec is not supported: during
    /// playback the Media Engine refuses a new source buffer (`AddSourceBuffer` 0x80700016,
    /// quota exceeded), so that needs a new media source.
    pub(super) fn switch_audio(&mut self) -> Result<()> {
        let Some(f) = self.feeds[1].as_mut() else { bail!("no audio source buffer") };
        f.queue.clear();
        f.done = false;
        f.appended = 0;
        self.switch[1].start();
        self.eos = false;
        Ok(())
    }

    /// The init segment of a new stream of track `i`: it goes in before the queued segments,
    /// and again after each seek.
    pub(super) fn push_init(&mut self, i: usize, data: Vec<u8>) {
        self.switch[i].set_init(data);
    }

    /// Queue 1 segment of track `i` (0 video, 1 audio); `None`: the track has no more.
    pub(super) fn push(&mut self, i: usize, data: Option<Vec<u8>>) {
        match (self.feeds[i].as_mut(), data) {
            (Some(f), Some(d)) => f.queue.push_back(d),
            (Some(f), None) => f.done = true,
            (None, d) => self.pending[i].push_back(d),
        }
    }

    /// The end of what track `i` has from the play position on ([`mfdash::held_end`]).
    pub(super) fn held_end(&self, i: usize) -> Option<f64> {
        // What the buffer has is of the old audio stream.
        if self.switch[i].clearing() {
            return None;
        }
        let now = self.time();
        let f = self.feeds[i].as_ref()?;
        // SAFETY: queries on a live source buffer and its range object.
        unsafe {
            let r = f.sb.GetBuffered().ok()?;
            mfdash::held_end((0..r.GetLength()).filter_map(|k| Some((r.GetStart(k).ok()?, r.GetEnd(k).ok()?))), now)
        }
    }

    /// Track `i` takes another segment: its queue is empty and less than AHEAD s are buffered.
    pub(super) fn wants(&self, i: usize) -> bool {
        let now = self.time();
        self.feeds[i].as_ref().is_some_and(|f| !f.done && f.queue.is_empty() && (f.appended == 0 || buffered_end(&f.sb, now) <= now + AHEAD))
    }

    pub(super) fn time(&self) -> f64 {
        // SAFETY: a query on the live engine.
        unsafe { self.engine.GetCurrentTime() }
    }

    /// Frames the engine has shown and dropped: counts only, no picture.
    pub(super) fn frames(&self) -> (u32, u32) {
        let count = |id: MF_MEDIA_ENGINE_STATISTIC| {
            // SAFETY: a number from the live engine.
            unsafe { self.ex.GetStatistics(id) }.ok().and_then(|v| u32::try_from(&v).ok()).unwrap_or(0)
        };
        (count(MF_MEDIA_ENGINE_STATISTIC_FRAMES_RENDERED), count(MF_MEDIA_ENGINE_STATISTIC_FRAMES_DROPPED))
    }

    /// What is known of the audio given to the engine: counts, the buffered range and the
    /// engine's settings. No sample of the protected pipeline comes here.
    pub(super) fn audio_stats(&self) -> mfdash::AudioStats {
        let now = self.time();
        // SAFETY: queries on the live engine, the source buffer and its range object.
        unsafe {
            let buffered = self.feeds[1].as_ref().and_then(|f| f.sb.GetBuffered().ok()).and_then(|r| {
                (0..r.GetLength()).find_map(|i| match (r.GetStart(i), r.GetEnd(i)) {
                    (Ok(a), Ok(b)) if a <= now + 0.5 && b >= now => Some((a, b)),
                    _ => None,
                })
            });
            mfdash::AudioStats { buffered, has_audio: self.engine.HasAudio().as_bool(), muted: self.engine.GetMuted().as_bool(), volume: self.engine.GetVolume(), ..self.audio }
        }
    }

    pub(super) fn is_paused(&self) -> bool {
        // SAFETY: a query on the live engine.
        unsafe { self.engine.IsPaused() }.as_bool()
    }

    pub(super) fn ended(&self) -> bool {
        self.ended
    }

    pub(super) fn set_paused(&self, paused: bool) {
        // SAFETY: plain calls on the live engine.
        let r = unsafe { if paused { self.engine.Pause() } else { self.engine.Play() } };
        if let Err(e) = r {
            eprintln!("[mfplay] pause or play failed code={}", mfdash::hresult_code(e.code().0));
        }
    }

    pub(super) fn set_muted(&self, muted: bool) {
        // SAFETY: a plain call on the live engine. The system volume is not changed.
        let _ = unsafe { self.engine.SetMuted(muted) };
    }

    /// Drop the queued segments and go to `t`; the caller then pushes the segments from `t` on.
    pub(super) fn seek(&mut self, t: f64) -> Result<()> {
        for (f, switch) in self.feeds.iter_mut().zip(&mut self.switch) {
            let Some(f) = f else { continue };
            f.queue.clear();
            f.done = false;
            switch.seek();
            // The remove of an audio switch takes all: it is not aborted.
            if switch.clearing() {
                continue;
            }
            // SAFETY: calls on the live source buffer. Abort drops an append under way.
            unsafe {
                if f.sb.GetUpdating().as_bool() {
                    let _ = f.sb.Abort();
                }
            }
            remove_stale(&f.sb, t, SEEK_BACK, self.media.duration, true);
        }
        self.eos = false;
        self.ended = false;
        // SAFETY: a plain call on the live engine.
        unsafe { self.engine.SetCurrentTime(t) }.map_err(|e| hr("SetCurrentTime", e))
    }

    /// Remove what was played more than `keep` s ago.
    pub(super) fn trim(&mut self, keep: f64) {
        // After the end of the stream a remove would open the source again.
        if self.eos {
            return;
        }
        let now = self.time();
        for (f, switch) in self.feeds.iter().zip(&self.switch) {
            let Some(f) = f else { continue };
            // SAFETY: a query on the live source buffer.
            if !switch.clearing() && !unsafe { f.sb.GetUpdating() }.as_bool() {
                remove_stale(&f.sb, now, keep, self.media.duration, false);
            }
        }
    }

    /// The picture fills the window (the engine keeps the aspect ratio; black borders).
    fn fit(&mut self) {
        let r = client_rect(self.hwnd);
        if r.right <= 0 || r.bottom <= 0 {
            return;
        }
        let black = MFARGB { rgbBlue: 0, rgbGreen: 0, rgbRed: 0, rgbAlpha: 255 };
        // SAFETY: the engine's own swap chain; before it exists the call only fails.
        let done = unsafe { self.ex.UpdateVideoStream(None, Some(&r), Some(&black)) };
        if done.is_ok() {
            eprintln!("[mfplay] video area {}x{}", r.right, r.bottom);
        }
    }

    pub(super) fn is_fullscreen(&self) -> bool {
        self.windowed.is_some()
    }

    /// Put the window at `at` (`None`: where it is), moved and if needed shrunk into the work
    /// area of that monitor, so the control bar is on the screen.
    pub(super) fn place(&self, at: Option<RECT>) {
        // SAFETY: queries and position of our live window.
        unsafe {
            let mut r = at.unwrap_or_default();
            if at.is_none() && GetWindowRect(self.hwnd, &mut r).is_err() {
                return;
            }
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if GetMonitorInfoW(MonitorFromRect(&r, MONITOR_DEFAULTTONEAREST), &mut mi).as_bool() {
                let w = mi.rcWork;
                let [left, top, right, bottom] = mfmedia::fit_into([r.left, r.top, r.right, r.bottom], [w.left, w.top, w.right, w.bottom]);
                r = RECT { left, top, right, bottom };
            }
            let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER);
        }
    }

    /// Borderless over the monitor of the window, and back.
    pub(super) fn set_fullscreen(&mut self, on: bool) {
        if on == self.is_fullscreen() {
            return;
        }
        // SAFETY: style and position of our live window.
        unsafe {
            // `F` of the browse window while minimized: the rectangle to keep is the restored one.
            if IsIconic(self.hwnd).as_bool() {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
            if on {
                let mut old = RECT::default();
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                let monitor = MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST);
                if GetWindowRect(self.hwnd, &mut old).is_err() || !GetMonitorInfoW(monitor, &mut mi).as_bool() {
                    return;
                }
                let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
                self.windowed = Some((style, old));
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (WS_POPUP | WS_VISIBLE).0 as isize);
                let m = mi.rcMonitor;
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_FRAMECHANGED);
            } else if let Some((style, r)) = self.windowed.take() {
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                let _ = SetWindowPos(self.hwnd, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_FRAMECHANGED | SWP_NOZORDER);
            }
        }
        eprintln!("[mfplay] fullscreen {}", if on { "on" } else { "off" });
        crate::window_state::record_player_fullscreen(on);
    }
}

impl Drop for Player {
    fn drop(&mut self) {
        // SAFETY: close the key session, shut the engine down, close the window.
        unsafe {
            let _ = self.session.Close();
            let _ = self.engine.Shutdown();
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

// ---------------------------------------------------------------- the test content probe

/// Download the init segment and the first `secs` (+1 segment) of `t` in order, on a thread.
fn download(idx: usize, t: Track, init: Vec<u8>, secs: f64, sink: Sink) {
    std::thread::spawn(move || {
        let agent = mfdash::agent();
        if !sink.segment(idx, Some(init)) {
            return;
        }
        for s in mfdash::segments_for(&t, secs) {
            match mfdash::fetch(&agent, &s.url) {
                Ok(b) => {
                    if !sink.segment(idx, Some(b)) {
                        return;
                    }
                }
                Err(e) => {
                    sink.fail(format!("segment {:.0} s of track {idx}: {e:#}", s.start));
                    return;
                }
            }
        }
        sink.segment(idx, None);
    });
}

/// Run the probe: the test content for `opts.secs` seconds in a window. Exit code 0 (Ok) needs
/// the license and the size line; anything else is an error.
pub fn probe(opts: &Options) -> Result<()> {
    startup()?;
    let agent = mfdash::agent();
    eprintln!("[mfplay] content={}", mfdash::MPD_URL);
    let mpd = String::from_utf8(mfdash::fetch(&agent, mfdash::MPD_URL).context("MPD")?).context("MPD text")?;
    let m: Manifest = mfdash::parse_mpd(&mpd, mfdash::MPD_URL, mfdash::MAX_HEIGHT)?;
    eprintln!("[mfplay] video {} {}x{} {} bit/s", m.video.mime, m.video.width, m.video.height, m.video.bandwidth);
    if let Some(a) = &m.audio {
        eprintln!("[mfplay] audio {} {} bit/s", a.mime, a.bandwidth);
    }
    let vinit = mfdash::fetch(&agent, &m.video.init).context("video init segment")?;
    let ainit = match &m.audio {
        Some(a) if !opts.no_audio => Some(mfdash::fetch(&agent, &a.init).context("audio init segment")?),
        _ => None,
    };
    let pssh = match mfdash::playready_pssh(&vinit) {
        Some(p) => p,
        None if !m.video.pro.is_empty() => mfdash::pssh_from_pro(&m.video.pro),
        None => bail!("no PlayReady pssh in the init segment or the MPD"),
    };

    let levels: Vec<Level> = match opts.level {
        Some(l) => vec![l],
        None => Level::TRY_ORDER.to_vec(),
    };
    let mut media = Media {
        video: m.video.mime.clone(),
        audio: m.audio.as_ref().map(|a| a.mime.clone()),
        width: m.video.width,
        height: m.video.height,
        duration: m.duration,
    };
    let (keys, level) = media_keys(&levels, &media)?;
    let license_level = opts.license_sl.unwrap_or(level);
    eprintln!("[mfplay] la_url {}", mfdash::license_cfg(license_level));
    // After the key system: its configuration keeps the audio capability.
    if opts.no_audio {
        media.audio = None;
        eprintln!("[mfplay] audio off");
    }
    let mut player = Player::new(keys, media, Some(&pssh), "omniplay mfprobe (PlayReady test content)")?;

    let secs = opts.secs as f64;
    let mut license_ok = false;
    let start = Instant::now();
    download(0, m.video.clone(), vinit, secs, player.sink());
    if let (Some(a), Some(init)) = (m.audio.clone(), ainit) {
        download(1, a, init, secs, player.sink());
    }
    let la = mfdash::license_url(license_level);

    loop {
        match player.step()? {
            Out::Closed => break,
            Out::Challenge(msg, kind) => {
                eprintln!("[mfplay] key message type={}", super::nfprobe::message_type(kind));
                eprintln!("{}", mfdash::line_len("challenge", msg.len()));
                let (body, headers) = match mfdash::license_request(&msg) {
                    Ok(r) => r,
                    Err(e) => {
                        eprintln!("{}", mfdash::line_license_error("key-message"));
                        return Err(e);
                    }
                };
                let (tx, la2) = (player.tx.clone(), la.clone());
                std::thread::spawn(move || {
                    let r = mfdash::post_license(&mfdash::agent(), &la2, &body, &headers);
                    let _ = tx.send(Ev::License(r));
                });
            }
            Out::License(Ok(lic)) => {
                eprintln!("{}", mfdash::line_len("license", lic.len()));
                match player.update(&lic) {
                    Ok(()) => {
                        eprintln!("{}", mfdash::line_license_ok(level));
                        license_ok = true;
                    }
                    Err(code) => {
                        eprintln!("{}", mfdash::line_license_error(&code));
                        bail!("key update failed");
                    }
                }
            }
            Out::License(Err(code)) => {
                eprintln!("{}", mfdash::line_license_error(&code));
                bail!("key exchange failed");
            }
            Out::Nothing => {}
        }
        let end = start + Duration::from_secs(opts.secs);
        if Instant::now() >= end && player.played().is_none_or(|p| p > SIZE_AFTER) {
            eprintln!("[mfplay] {} s done", opts.secs);
            break;
        }
        // A hard stop when nothing plays: 30 s after the run time.
        if Instant::now() >= end + Duration::from_secs(30) {
            bail!("no playback");
        }
    }

    if !license_ok {
        bail!("key exchange did not finish");
    }
    if !player.size_done() {
        bail!("no size line: playback did not run {} s", SIZE_AFTER.as_secs());
    }
    Ok(())
}
