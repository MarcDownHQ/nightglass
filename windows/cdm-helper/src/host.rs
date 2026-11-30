//! The CDM library, one instance of it, and the host objects it calls back into.

use std::ffi::{CString, c_char, c_void};
use std::path::Path;
use std::ptr::null_mut;
use std::time::{SystemTime, UNIX_EPOCH};

use nightglass_drm::decode::{Chroma, PixelFormat};

use crate::ffi::*;

/// What the CDM tells the host. Some calls must not reach back into the CDM before it returns: those are `deferred`.
pub trait Callbacks {
    fn set_timer(&self, delay_ms: i64, context: usize);
    fn initialized(&self, success: bool);
    fn new_session(&self, promise: u32, session: String);
    fn resolved(&self, promise: u32);
    fn rejected(&self, promise: u32, exception: u32, system_code: u32, message: String);
    fn message(&self, session: String, kind: u32, message: Vec<u8>);
    fn keys(&self, session: String, keys: Vec<KeyStatus>);
    fn expiration(&self, session: String, time: f64);
    fn closed(&self, session: String);
    fn deferred(&self, call: Deferred);
    fn decoder_ready(&self, status: u32);
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyStatus {
    pub kid: Vec<u8>,
    pub status: u32,
    pub system_code: u32,
}

/// Answers the CDM waits for, given once its current call has returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deferred {
    OutputProtection,
    PlatformChallenge,
    StorageId(u32),
}

/// `cdm::Host_10`. Lives as long as the instance that was given it.
#[repr(C)]
pub struct Host {
    vtable: *const Host10Vtable<Host>,
    callbacks: Box<dyn Callbacks>,
}

impl Host {
    pub fn new(callbacks: Box<dyn Callbacks>) -> Box<Host> {
        Box::new(Host { vtable: &HOST_VTABLE, callbacks })
    }
}

static HOST_VTABLE: Host10Vtable<Host> = Host10Vtable {
    allocate: host_allocate,
    set_timer: host_set_timer,
    get_current_wall_time: host_wall_time,
    on_initialized: host_initialized,
    on_resolve_key_status_promise: host_key_status,
    on_resolve_new_session_promise: host_new_session,
    on_resolve_promise: host_resolved,
    on_reject_promise: host_rejected,
    on_session_message: host_message,
    on_session_keys_change: host_keys,
    on_expiration_change: host_expiration,
    on_session_closed: host_closed,
    send_platform_challenge: host_platform_challenge,
    enable_output_protection: host_enable_output_protection,
    query_output_protection_status: host_query_output_protection,
    on_deferred_initialization_done: host_deferred_initialization_done,
    create_file_io: host_create_file_io,
    request_storage_id: host_request_storage_id,
    destructors: [never_destroyed; size_of::<Destructors>() / size_of::<usize>()],
};

fn callbacks<'a>(host: *mut Host) -> &'a dyn Callbacks {
    unsafe { &*(*host).callbacks }
}

fn text(data: *const c_char, size: u32) -> String {
    String::from_utf8_lossy(bytes(data.cast(), size)).into_owned()
}

fn bytes<'a>(data: *const u8, size: u32) -> &'a [u8] {
    if data.is_null() || size == 0 { &[] } else { unsafe { std::slice::from_raw_parts(data, size as usize) } }
}

extern "C" fn host_allocate(_: *mut Host, capacity: u32) -> *mut Buffer {
    HeapBuffer::allocate(capacity)
}

extern "C" fn host_set_timer(host: *mut Host, delay_ms: i64, context: *mut c_void) {
    callbacks(host).set_timer(delay_ms, context as usize);
}

extern "C" fn host_wall_time(_: *mut Host) -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64())
}

extern "C" fn host_initialized(host: *mut Host, success: bool) {
    callbacks(host).initialized(success);
}

extern "C" fn host_key_status(host: *mut Host, promise: u32, _status: u32) {
    callbacks(host).resolved(promise);
}

extern "C" fn host_new_session(host: *mut Host, promise: u32, session: *const c_char, size: u32) {
    callbacks(host).new_session(promise, text(session, size));
}

extern "C" fn host_resolved(host: *mut Host, promise: u32) {
    callbacks(host).resolved(promise);
}

extern "C" fn host_rejected(host: *mut Host, promise: u32, exception: u32, system_code: u32, message: *const c_char, size: u32) {
    callbacks(host).rejected(promise, exception, system_code, text(message, size));
}

extern "C" fn host_message(host: *mut Host, session: *const c_char, session_size: u32, kind: u32, message: *const c_char, size: u32) {
    callbacks(host).message(text(session, session_size), kind, bytes(message.cast(), size).to_vec());
}

extern "C" fn host_keys(host: *mut Host, session: *const c_char, session_size: u32, _new_usable: bool, keys: *const KeyInformation, count: u32) {
    let keys = if keys.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(keys, count as usize) } };
    let keys = keys.iter().map(|k| KeyStatus { kid: bytes(k.key_id, k.key_id_size).to_vec(), status: k.status, system_code: k.system_code }).collect();
    callbacks(host).keys(text(session, session_size), keys);
}

extern "C" fn host_expiration(host: *mut Host, session: *const c_char, size: u32, time: f64) {
    callbacks(host).expiration(text(session, size), time);
}

extern "C" fn host_closed(host: *mut Host, session: *const c_char, size: u32) {
    callbacks(host).closed(text(session, size));
}

extern "C" fn host_platform_challenge(host: *mut Host, _: *const c_char, _: u32, _: *const c_char, _: u32) {
    callbacks(host).deferred(Deferred::PlatformChallenge);
}

extern "C" fn host_enable_output_protection(_: *mut Host, _: u32) {}

extern "C" fn host_query_output_protection(host: *mut Host) {
    callbacks(host).deferred(Deferred::OutputProtection);
}

extern "C" fn host_deferred_initialization_done(host: *mut Host, stream: u32, status: u32) {
    if stream == STREAM_VIDEO {
        callbacks(host).decoder_ready(status);
    }
}

extern "C" fn host_create_file_io(_: *mut Host, _: *mut c_void) -> *mut c_void {
    null_mut()
}

extern "C" fn host_request_storage_id(host: *mut Host, version: u32) {
    callbacks(host).deferred(Deferred::StorageId(version));
}

/// `cdm::Buffer` on the Rust heap.
#[repr(C)]
struct HeapBuffer {
    base: Buffer,
    data: Vec<u8>,
    size: u32,
}

static BUFFER_VTABLE: BufferVtable = BufferVtable {
    destroy: buffer_destroy,
    capacity: buffer_capacity,
    data: buffer_data,
    set_size: buffer_set_size,
    size: buffer_size,
    destructors: [never_destroyed; size_of::<Destructors>() / size_of::<usize>()],
};

impl HeapBuffer {
    fn allocate(capacity: u32) -> *mut Buffer {
        let buffer = Box::new(HeapBuffer { base: Buffer { vtable: &BUFFER_VTABLE }, data: vec![0; capacity as usize], size: 0 });
        Box::into_raw(buffer).cast()
    }

    /// The bytes the CDM wrote, and the buffer given back.
    fn take(buffer: *mut Buffer) -> Vec<u8> {
        let buffer = unsafe { Box::from_raw(buffer.cast::<HeapBuffer>()) };
        let mut data = buffer.data;
        data.truncate(buffer.size as usize);
        data
    }
}

extern "C" fn buffer_destroy(buffer: *mut Buffer) {
    drop(unsafe { Box::from_raw(buffer.cast::<HeapBuffer>()) });
}

extern "C" fn buffer_capacity(buffer: *const Buffer) -> u32 {
    unsafe { (*buffer.cast::<HeapBuffer>()).data.len() as u32 }
}

extern "C" fn buffer_data(buffer: *mut Buffer) -> *mut u8 {
    unsafe { (*buffer.cast::<HeapBuffer>()).data.as_mut_ptr() }
}

extern "C" fn buffer_set_size(buffer: *mut Buffer, size: u32) {
    let buffer = unsafe { &mut *buffer.cast::<HeapBuffer>() };
    buffer.size = size.min(buffer.data.len() as u32);
}

extern "C" fn buffer_size(buffer: *const Buffer) -> u32 {
    unsafe { (*buffer.cast::<HeapBuffer>()).size }
}

/// `cdm::DecryptedBlock` for one `Decrypt` call.
#[repr(C)]
struct Block {
    base: DecryptedBlock,
    buffer: *mut Buffer,
    timestamp: i64,
}

static BLOCK_VTABLE: DecryptedBlockVtable = DecryptedBlockVtable {
    set_decrypted_buffer: block_set_buffer,
    decrypted_buffer: block_buffer,
    set_timestamp: block_set_timestamp,
    timestamp: block_timestamp,
    destructors: [never_destroyed; size_of::<Destructors>() / size_of::<usize>()],
};

extern "C" fn block_set_buffer(block: *mut DecryptedBlock, buffer: *mut Buffer) {
    let block = unsafe { &mut *block.cast::<Block>() };
    if !block.buffer.is_null() && block.buffer != buffer {
        drop(HeapBuffer::take(block.buffer));
    }
    block.buffer = buffer;
}

extern "C" fn block_buffer(block: *mut DecryptedBlock) -> *mut Buffer {
    unsafe { (*block.cast::<Block>()).buffer }
}

extern "C" fn block_set_timestamp(block: *mut DecryptedBlock, timestamp: i64) {
    unsafe { (*block.cast::<Block>()).timestamp = timestamp };
}

extern "C" fn block_timestamp(block: *const DecryptedBlock) -> i64 {
    unsafe { (*block.cast::<Block>()).timestamp }
}

/// `cdm::VideoFrame` for one `DecryptAndDecodeFrame` call.
#[repr(C)]
pub struct Frame {
    base: VideoFrame,
    format: u32,
    size: Size,
    buffer: *mut Buffer,
    offsets: [u32; PLANES],
    strides: [u32; PLANES],
    timestamp: i64,
}

static FRAME_VTABLE: VideoFrameVtable = VideoFrameVtable {
    set_format: frame_set_format,
    format: frame_format,
    set_size: frame_set_size,
    size: frame_size,
    set_frame_buffer: frame_set_buffer,
    frame_buffer: frame_get_buffer,
    set_plane_offset: frame_set_offset,
    plane_offset: frame_offset,
    set_stride: frame_set_stride,
    stride: frame_stride,
    set_timestamp: frame_set_timestamp,
    timestamp: frame_timestamp,
    destructors: [never_destroyed; size_of::<Destructors>() / size_of::<usize>()],
};

fn frame<'a>(frame: *const VideoFrame) -> &'a mut Frame {
    unsafe { &mut *frame.cast::<Frame>().cast_mut() }
}

extern "C" fn frame_set_format(f: *mut VideoFrame, format: u32) {
    frame(f).format = format;
}

extern "C" fn frame_format(f: *const VideoFrame) -> u32 {
    frame(f).format
}

extern "C" fn frame_set_size(f: *mut VideoFrame, size: Size) {
    frame(f).size = size;
}

#[cfg(windows)]
extern "C" fn frame_size(f: *const VideoFrame, out: *mut Size) -> *mut Size {
    unsafe { out.write(frame(f).size) };
    out
}

#[cfg(not(windows))]
extern "C" fn frame_size(f: *const VideoFrame) -> Size {
    frame(f).size
}

extern "C" fn frame_set_buffer(f: *mut VideoFrame, buffer: *mut Buffer) {
    let f = frame(f);
    if !f.buffer.is_null() && f.buffer != buffer {
        drop(HeapBuffer::take(f.buffer));
    }
    f.buffer = buffer;
}

extern "C" fn frame_get_buffer(f: *mut VideoFrame) -> *mut Buffer {
    frame(f).buffer
}

extern "C" fn frame_set_offset(f: *mut VideoFrame, plane: u32, offset: u32) {
    if let Some(slot) = frame(f).offsets.get_mut(plane as usize) {
        *slot = offset;
    }
}

extern "C" fn frame_offset(f: *mut VideoFrame, plane: u32) -> u32 {
    frame(f).offsets.get(plane as usize).copied().unwrap_or(0)
}

extern "C" fn frame_set_stride(f: *mut VideoFrame, plane: u32, stride: u32) {
    if let Some(slot) = frame(f).strides.get_mut(plane as usize) {
        *slot = stride;
    }
}

extern "C" fn frame_stride(f: *mut VideoFrame, plane: u32) -> u32 {
    frame(f).strides.get(plane as usize).copied().unwrap_or(0)
}

extern "C" fn frame_set_timestamp(f: *mut VideoFrame, timestamp: i64) {
    frame(f).timestamp = timestamp;
}

extern "C" fn frame_timestamp(f: *const VideoFrame) -> i64 {
    frame(f).timestamp
}

/// A decoded picture, out of the CDM.
pub struct Picture {
    pub format: u32,
    pub width: u32,
    pub height: u32,
    pub timestamp: i64,
    data: Vec<u8>,
    offsets: [u32; PLANES],
    strides: [u32; PLANES],
}

impl Frame {
    fn new() -> Frame {
        Frame { base: VideoFrame { vtable: &FRAME_VTABLE }, format: 0, size: Size::default(), buffer: null_mut(), offsets: [0; PLANES], strides: [0; PLANES], timestamp: 0 }
    }

    fn picture(mut self) -> Option<Picture> {
        let buffer = std::mem::replace(&mut self.buffer, null_mut());
        if buffer.is_null() {
            return None;
        }
        let data = HeapBuffer::take(buffer);
        let (width, height) = (u32::try_from(self.size.width).ok()?, u32::try_from(self.size.height).ok()?);
        Some(Picture { format: self.format, width, height, timestamp: self.timestamp, data, offsets: self.offsets, strides: self.strides })
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        if !self.buffer.is_null() {
            drop(HeapBuffer::take(self.buffer));
        }
    }
}

impl Picture {
    /// Its layout once packed.
    pub fn pixel_format(&self) -> Result<PixelFormat, String> {
        let (chroma, bits) = match self.format {
            format::I420 | format::YV12 => (Chroma::Yuv420, 8),
            format::YUV420P9 => (Chroma::Yuv420, 9),
            format::YUV420P10 => (Chroma::Yuv420, 10),
            format::YUV420P12 => (Chroma::Yuv420, 12),
            format::YUV422P9 => (Chroma::Yuv422, 9),
            format::YUV422P10 => (Chroma::Yuv422, 10),
            format::YUV422P12 => (Chroma::Yuv422, 12),
            format::YUV444P9 => (Chroma::Yuv444, 9),
            format::YUV444P10 => (Chroma::Yuv444, 10),
            format::YUV444P12 => (Chroma::Yuv444, 12),
            other => return Err(format!("the CDM decoded to video format {other}, which Nightglass doesn't know")),
        };
        Ok(PixelFormat { chroma, bits })
    }

    /// The picture into `out`, Y then U then V and each row as wide as its plane, whichever order and stride the
    /// CDM laid its planes in. An error when its format is unknown or its planes overrun its buffer.
    pub fn pack(&self, out: &mut [u8]) -> Result<(usize, PixelFormat), String> {
        let pixel_format = self.pixel_format()?;
        let (w, h) = (self.width as usize, self.height as usize);
        let size = pixel_format.size(w, h);
        if size > out.len() {
            return Err(format!("a picture of {size} bytes for {} of shared memory", out.len()));
        }
        let mut at = 0;
        for (plane, (pw, ph)) in pixel_format.planes(w, h).into_iter().enumerate() {
            let row = pw * pixel_format.sample_bytes();
            let (offset, stride) = (self.offsets[plane] as usize, self.strides[plane] as usize);
            if ph > 0 && (stride < row || offset + stride * (ph - 1) + row > self.data.len()) {
                return Err(format!("plane {plane} overruns the picture's buffer"));
            }
            for line in 0..ph {
                let from = offset + line * stride;
                out[at..at + row].copy_from_slice(&self.data[from..from + row]);
                at += row;
            }
        }
        Ok((size, pixel_format))
    }
}

/// The CDM library, loaded and initialised once for the process.
pub struct Module {
    _library: std::mem::ManuallyDrop<libloading::Library>,
    create: CreateCdmInstanceFn,
    version: String,
}

impl Module {
    pub fn load(path: &Path) -> Result<Module, String> {
        #[cfg(windows)]
        if let Ok(dxva) = unsafe { libloading::Library::new("dxva2.dll") } {
            std::mem::forget(dxva);
        }
        let library = unsafe { libloading::Library::new(path) }.map_err(|e| format!("{}: {e}", path.display()))?;
        let symbol = |name: &str| format!("{name}: {}", path.display());
        unsafe {
            let initialize: InitializeCdmModuleFn = *library.get::<InitializeCdmModuleFn>(format!("InitializeCdmModule_{MODULE_VERSION}").as_bytes()).map_err(|_| symbol("InitializeCdmModule"))?;
            let create: CreateCdmInstanceFn = *library.get::<CreateCdmInstanceFn>(b"CreateCdmInstance").map_err(|_| symbol("CreateCdmInstance"))?;
            let get_version: GetCdmVersionFn = *library.get::<GetCdmVersionFn>(b"GetCdmVersion").map_err(|_| symbol("GetCdmVersion"))?;
            let version = get_version();
            let version = if version.is_null() { String::new() } else { std::ffi::CStr::from_ptr(version).to_string_lossy().into_owned() };
            initialize();
            Ok(Module { _library: std::mem::ManuallyDrop::new(library), create, version })
        }
    }

    pub fn version(&self) -> &str {
        &self.version
    }

    /// A CDM instance for Widevine, calling back into `host`, which must outlive it.
    pub fn create(&self, host: &mut Host) -> Result<Instance, String> {
        let key_system = CString::new(KEY_SYSTEM).expect("key system");
        let host: *mut Host = host;
        let cdm = unsafe { (self.create)(INTERFACE_VERSION, key_system.as_ptr(), KEY_SYSTEM.len() as u32, get_host, host.cast()) };
        if cdm.is_null() {
            return Err(format!("the CDM refused interface {INTERFACE_VERSION}"));
        }
        Ok(Instance(cdm.cast()))
    }
}

extern "C" fn get_host(version: i32, user_data: *mut c_void) -> *mut c_void {
    if version == HOST_VERSION { user_data } else { null_mut() }
}

/// `cdm::ContentDecryptionModule_10`. Never destroyed: a CDM destroyed with sessions open may crash, and the
/// helper's process ends with it anyway.
pub struct Instance(*mut Cdm10);

/// What one sample needs for `Decrypt`.
pub struct Encrypted<'a> {
    pub data: &'a [u8],
    pub scheme: u32,
    pub kid: &'a [u8],
    pub iv: &'a [u8],
    pub subsamples: &'a [SubsampleEntry],
    pub pattern: Pattern,
}

impl Instance {
    fn vtable(&self) -> &Cdm10Vtable {
        unsafe { &*(*self.0).vtable }
    }

    pub fn initialize(&self, distinctive_identifier: bool, persistent_state: bool) {
        unsafe { (self.vtable().initialize)(self.0, distinctive_identifier, persistent_state, false) }
    }

    pub fn set_server_certificate(&self, promise: u32, certificate: &[u8]) {
        unsafe { (self.vtable().set_server_certificate)(self.0, promise, certificate.as_ptr(), certificate.len() as u32) }
    }

    pub fn create_session(&self, promise: u32, pssh: &[u8]) {
        unsafe { (self.vtable().create_session_and_generate_request)(self.0, promise, SESSION_TEMPORARY, INIT_DATA_CENC, pssh.as_ptr(), pssh.len() as u32) }
    }

    pub fn update_session(&self, promise: u32, session: &str, response: &[u8]) {
        unsafe { (self.vtable().update_session)(self.0, promise, session.as_ptr().cast(), session.len() as u32, response.as_ptr(), response.len() as u32) }
    }

    pub fn close_session(&self, promise: u32, session: &str) {
        unsafe { (self.vtable().close_session)(self.0, promise, session.as_ptr().cast(), session.len() as u32) }
    }

    pub fn timer_expired(&self, context: usize) {
        unsafe { (self.vtable().timer_expired)(self.0, context as *mut c_void) }
    }

    pub fn answer(&self, call: Deferred) {
        unsafe {
            match call {
                Deferred::OutputProtection => (self.vtable().on_query_output_protection_status)(self.0, QUERY_FAILED, 0, 0),
                Deferred::PlatformChallenge => {
                    let empty = PlatformChallengeResponse {
                        signed_data: std::ptr::null(),
                        signed_data_length: 0,
                        signed_data_signature: std::ptr::null(),
                        signed_data_signature_length: 0,
                        platform_key_certificate: std::ptr::null(),
                        platform_key_certificate_length: 0,
                    };
                    (self.vtable().on_platform_challenge_response)(self.0, &empty)
                }
                Deferred::StorageId(version) => (self.vtable().on_storage_id)(self.0, version, std::ptr::null(), 0),
            }
        }
    }

    pub fn initialize_video_decoder(&self, codec: u32, profile: u32, color_space: ColorSpace, size: Size, extra: &[u8], scheme: u32) -> u32 {
        let config = VideoDecoderConfig2 {
            codec,
            profile,
            format: format::I420,
            color_space,
            coded_size: size,
            extra_data: if extra.is_empty() { std::ptr::null() } else { extra.as_ptr() },
            extra_data_size: extra.len() as u32,
            encryption_scheme: scheme,
        };
        unsafe { (self.vtable().initialize_video_decoder)(self.0, &config) }
    }

    pub fn reset_video_decoder(&self) {
        unsafe { (self.vtable().reset_decoder)(self.0, STREAM_VIDEO) }
    }

    pub fn deinitialize_video_decoder(&self) {
        unsafe { (self.vtable().deinitialize_decoder)(self.0, STREAM_VIDEO) }
    }

    /// The picture the decoder gives back for one more sample (none drains it), none while it needs more, or the
    /// CDM's status.
    pub fn decode(&self, sample: Option<&Encrypted>, timestamp: i64) -> Result<Option<Picture>, u32> {
        let input = match sample {
            Some(sample) => Self::input(sample, timestamp),
            None => InputBuffer2 {
                data: std::ptr::null(),
                data_size: 0,
                encryption_scheme: scheme::UNENCRYPTED,
                key_id: std::ptr::null(),
                key_id_size: 0,
                _pad0: 0,
                iv: std::ptr::null(),
                iv_size: 0,
                _pad1: 0,
                subsamples: std::ptr::null(),
                num_subsamples: 0,
                _pad2: 0,
                pattern: Pattern::default(),
                timestamp,
            },
        };
        let mut frame = Frame::new();
        let status = unsafe { (self.vtable().decrypt_and_decode_frame)(self.0, &input, (&mut frame as *mut Frame).cast()) };
        match status {
            status::SUCCESS => frame.picture().map(Some).ok_or(status::DECODE_ERROR),
            status::NEED_MORE_DATA => Ok(None),
            status => Err(status),
        }
    }

    fn input(sample: &Encrypted, timestamp: i64) -> InputBuffer2 {
        let clear = sample.scheme == scheme::UNENCRYPTED;
        InputBuffer2 {
            data: sample.data.as_ptr(),
            data_size: sample.data.len() as u32,
            encryption_scheme: sample.scheme,
            key_id: if clear { std::ptr::null() } else { sample.kid.as_ptr() },
            key_id_size: if clear { 0 } else { sample.kid.len() as u32 },
            _pad0: 0,
            iv: if clear { std::ptr::null() } else { sample.iv.as_ptr() },
            iv_size: if clear { 0 } else { sample.iv.len() as u32 },
            _pad1: 0,
            subsamples: if sample.subsamples.is_empty() { std::ptr::null() } else { sample.subsamples.as_ptr() },
            num_subsamples: sample.subsamples.len() as u32,
            _pad2: 0,
            pattern: sample.pattern,
            timestamp,
        }
    }

    /// The clear sample, or the CDM's status.
    pub fn decrypt(&self, sample: &Encrypted) -> Result<Vec<u8>, u32> {
        let input = Self::input(sample, 0);
        let mut block = Block { base: DecryptedBlock { vtable: &BLOCK_VTABLE }, buffer: null_mut(), timestamp: 0 };
        let status = unsafe { (self.vtable().decrypt)(self.0, &input, (&mut block as *mut Block).cast()) };
        let clear = (!block.buffer.is_null()).then(|| HeapBuffer::take(block.buffer));
        match (status, clear) {
            (status::SUCCESS, Some(clear)) => Ok(clear),
            (status::SUCCESS, None) => Err(status::DECRYPT_ERROR),
            (status, _) => Err(status),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn picture(format: u32, width: u32, height: u32, data: Vec<u8>, offsets: [u32; PLANES], strides: [u32; PLANES]) -> Picture {
        Picture { format, width, height, timestamp: 0, data, offsets, strides }
    }

    #[test]
    fn pictures_pack_whatever_their_planes_order_and_stride() {
        let yv12 = picture(format::YV12, 2, 2, vec![1, 2, 0, 3, 4, 0, 9, 0, 7, 0], [0, 8, 6], [3, 2, 2]);
        let mut out = [0; 6];
        assert_eq!(yv12.pack(&mut out).unwrap(), (6, PixelFormat::I420));
        assert_eq!(out, [1, 2, 3, 4, 7, 9]);
        let ten = picture(format::YUV420P10, 2, 1, vec![1, 2, 3, 4, 5, 6, 7, 8], [0, 4, 6], [4, 2, 2]);
        let mut out = [0; 8];
        assert_eq!(ten.pack(&mut out).unwrap(), (8, PixelFormat { chroma: Chroma::Yuv420, bits: 10 }));
        assert_eq!(out, [1, 2, 3, 4, 5, 6, 7, 8]);
        let wide = picture(format::YUV444P12, 1, 1, vec![0; 6], [0, 2, 4], [2, 2, 2]);
        assert_eq!(wide.pack(&mut [0; 6]).unwrap().1, PixelFormat { chroma: Chroma::Yuv444, bits: 12 });
        assert!(picture(format::YUV422P10, 2, 2, vec![0; 8], [0, 4, 6], [2, 1, 1]).pack(&mut [0; 32]).is_err(), "strides narrower than a row");
        assert!(picture(99, 2, 2, vec![0; 8], [0; 3], [2; 3]).pack(&mut [0; 32]).unwrap_err().contains("video format 99"));
    }
}
