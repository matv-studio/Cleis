//! The back camera's frames (D-294), for the pairing QR of the first launch: Camera2 of the NDK
//! (`libcamera2ndk`) into an `AImageReader` (`libmediandk`), YUV 420, of which only the
//! brightness plane is kept. Written for Cleis; no Java code (the activity is a
//! `NativeActivity`).
//!
//! The CAMERA permission is asked by `requestPermissions` on the activity; `NativeActivity`
//! does not hear the answer, so the app asks `permitted()` again until it changes. One camera
//! at a time: `start` stops the previous one. The latest frame waits in `LATEST` with its
//! number; the app takes it when the number grew (`latest`).

use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use ndk_sys as sys;

use super::clipboard::Jni;
use super::jni_entry::activity_as_ptr;

#[link(name = "camera2ndk")]
unsafe extern "C" {}

const PERMISSION: &str = "android.permission.CAMERA";
/// The frames' size: offered by every back camera, enough for a QR at arm's length.
const WIDTH: i32 = 1280;
const HEIGHT: i32 = 720;

/// The brightness of a frame, row after row (`width` bytes a row), and how far the sensor is
/// turned from the screen's upright (degrees, clockwise).
#[derive(Clone)]
pub struct Frame {
    pub width: usize,
    pub height: usize,
    pub gray: Vec<u8>,
    pub rotation: u32,
}

static LATEST: Mutex<Option<Frame>> = Mutex::new(None);
static SEQ: AtomicU64 = AtomicU64::new(0);
static ROTATION: AtomicU64 = AtomicU64::new(90);
static RUNNING: Mutex<Option<Running>> = Mutex::new(None);

/// True once the person allowed the camera.
pub fn permitted() -> bool {
    let Some(j) = Jni::get() else { return false };
    let activity = activity_as_ptr();
    if activity.is_null() {
        return false;
    }
    let name = j.string(PERMISSION);
    let r = j.call_int(
        activity,
        c"checkSelfPermission",
        c"(Ljava/lang/String;)I",
        &[name as i64],
    );
    j.drop_ref(name);
    r == Some(0)
}

/// Shows the system's question for the camera (answered later: see `permitted`).
pub fn ask() -> bool {
    let Some(j) = Jni::get() else { return false };
    let activity = activity_as_ptr();
    if activity.is_null() {
        return false;
    }
    let arr = j.string_array(&[PERMISSION]);
    if arr.is_null() {
        return false;
    }
    let ok = j.call_void(
        activity,
        c"requestPermissions",
        c"([Ljava/lang/String;I)V",
        &[arr as i64, 7],
    );
    j.drop_ref(arr);
    ok
}

/// The frame after number `after`, with its number.
pub fn latest(after: u64) -> Option<(u64, Frame)> {
    let n = SEQ.load(Ordering::Acquire);
    if n <= after {
        return None;
    }
    let f = LATEST.lock().ok()?.clone()?;
    Some((n, f))
}

/// Everything the NDK handed out for one running camera, freed in `stop`.
struct Running {
    manager: *mut sys::ACameraManager,
    device: *mut sys::ACameraDevice,
    reader: *mut sys::AImageReader,
    output: *mut sys::ACaptureSessionOutput,
    container: *mut sys::ACaptureSessionOutputContainer,
    target: *mut sys::ACameraOutputTarget,
    request: *mut sys::ACaptureRequest,
    session: *mut sys::ACameraCaptureSession,
    // Kept alive as long as the NDK may call them.
    _device_cbs: Box<sys::ACameraDevice_StateCallbacks>,
    _session_cbs: Box<sys::ACameraCaptureSession_stateCallbacks>,
    _listener: Box<sys::AImageReader_ImageListener>,
}

// The pointers are only touched under `RUNNING`'s lock, and the NDK's objects may be used from
// any thread.
unsafe impl Send for Running {}

unsafe extern "C" fn on_device(_: *mut c_void, _: *mut sys::ACameraDevice) {
    log::warn!("camera disconnected");
}

unsafe extern "C" fn on_device_error(_: *mut c_void, _: *mut sys::ACameraDevice, err: c_int) {
    log::warn!("camera error {err}");
}

unsafe extern "C" fn on_session(_: *mut c_void, _: *mut sys::ACameraCaptureSession) {}

/// A new frame: its brightness plane copied, row padding dropped.
unsafe extern "C" fn on_image(_: *mut c_void, reader: *mut sys::AImageReader) {
    let mut image: *mut sys::AImage = std::ptr::null_mut();
    if unsafe { sys::AImageReader_acquireLatestImage(reader, &mut image) }
        != sys::media_status_t::AMEDIA_OK
        || image.is_null()
    {
        return;
    }
    let (mut w, mut h, mut stride, mut len) = (0i32, 0i32, 0i32, 0 as c_int);
    let mut data: *mut u8 = std::ptr::null_mut();
    let ok = unsafe {
        sys::AImage_getWidth(image, &mut w) == sys::media_status_t::AMEDIA_OK
            && sys::AImage_getHeight(image, &mut h) == sys::media_status_t::AMEDIA_OK
            && sys::AImage_getPlaneRowStride(image, 0, &mut stride)
                == sys::media_status_t::AMEDIA_OK
            && sys::AImage_getPlaneData(image, 0, &mut data, &mut len)
                == sys::media_status_t::AMEDIA_OK
    };
    let (w, h, stride) = (w.max(0) as usize, h.max(0) as usize, stride.max(0) as usize);
    if ok
        && !data.is_null()
        && w > 0
        && h > 0
        && stride >= w
        && len as usize >= stride * (h - 1) + w
    {
        let plane = unsafe { std::slice::from_raw_parts(data, len as usize) };
        let mut gray = Vec::with_capacity(w * h);
        for row in 0..h {
            gray.extend_from_slice(&plane[row * stride..row * stride + w]);
        }
        if let Ok(mut l) = LATEST.lock() {
            *l = Some(Frame {
                width: w,
                height: h,
                gray,
                rotation: ROTATION.load(Ordering::Relaxed) as u32,
            });
        }
        SEQ.fetch_add(1, Ordering::AcqRel);
    }
    unsafe { sys::AImage_delete(image) };
}

/// The first back camera's id and its sensor's turn (the first camera when none faces back).
fn back_camera(manager: *mut sys::ACameraManager) -> Option<(Vec<u8>, i32)> {
    let mut list: *mut sys::ACameraIdList = std::ptr::null_mut();
    if unsafe { sys::ACameraManager_getCameraIdList(manager, &mut list) }
        != sys::camera_status_t::ACAMERA_OK
        || list.is_null()
    {
        return None;
    }
    let mut found: Option<(Vec<u8>, i32)> = None;
    let n = unsafe { (*list).numCameras }.max(0) as usize;
    for i in 0..n {
        let id = unsafe { *(*list).cameraIds.add(i) };
        if id.is_null() {
            continue;
        }
        let mut meta: *mut sys::ACameraMetadata = std::ptr::null_mut();
        if unsafe { sys::ACameraManager_getCameraCharacteristics(manager, id, &mut meta) }
            != sys::camera_status_t::ACAMERA_OK
            || meta.is_null()
        {
            continue;
        }
        let mut e: sys::ACameraMetadata_const_entry = unsafe { std::mem::zeroed() };
        let back = unsafe {
            sys::ACameraMetadata_getConstEntry(
                meta,
                sys::acamera_metadata_tag::ACAMERA_LENS_FACING.0,
                &mut e,
            ) == sys::camera_status_t::ACAMERA_OK
                && e.count > 0
                && u32::from(*e.data.u8_)
                    == sys::acamera_metadata_enum_acamera_lens_facing::ACAMERA_LENS_FACING_BACK.0
        };
        let mut turn = 90;
        let mut o: sys::ACameraMetadata_const_entry = unsafe { std::mem::zeroed() };
        if unsafe {
            sys::ACameraMetadata_getConstEntry(
                meta,
                sys::acamera_metadata_tag::ACAMERA_SENSOR_ORIENTATION.0,
                &mut o,
            )
        } == sys::camera_status_t::ACAMERA_OK
            && o.count > 0
        {
            turn = unsafe { *o.data.i32_ };
        }
        unsafe { sys::ACameraMetadata_free(meta) };
        let id = unsafe { CStr::from_ptr(id) }.to_bytes_with_nul().to_vec();
        if back {
            found = Some((id, turn));
            break;
        }
        if found.is_none() {
            found = Some((id, turn));
        }
    }
    unsafe { sys::ACameraManager_deleteCameraIdList(list) };
    found
}

/// Opens the back camera and starts sending frames to `LATEST`.
pub fn start() -> Result<(), String> {
    stop();
    if !permitted() {
        return Err("camera not allowed".into());
    }
    let manager = unsafe { sys::ACameraManager_create() };
    if manager.is_null() {
        return Err("no camera manager".into());
    }
    let mut r = Running {
        manager,
        device: std::ptr::null_mut(),
        reader: std::ptr::null_mut(),
        output: std::ptr::null_mut(),
        container: std::ptr::null_mut(),
        target: std::ptr::null_mut(),
        request: std::ptr::null_mut(),
        session: std::ptr::null_mut(),
        _device_cbs: Box::new(sys::ACameraDevice_StateCallbacks {
            context: std::ptr::null_mut(),
            onDisconnected: Some(on_device),
            onError: Some(on_device_error),
        }),
        _session_cbs: Box::new(sys::ACameraCaptureSession_stateCallbacks {
            context: std::ptr::null_mut(),
            onClosed: Some(on_session),
            onReady: Some(on_session),
            onActive: Some(on_session),
        }),
        _listener: Box::new(sys::AImageReader_ImageListener {
            context: std::ptr::null_mut(),
            onImageAvailable: Some(on_image),
        }),
    };
    let res = open(&mut r);
    // Whatever was made is kept, so that `stop` frees it, the failure included.
    if let Ok(mut g) = RUNNING.lock() {
        *g = Some(r);
    }
    if res.is_err() {
        stop();
    }
    res
}

fn open(r: &mut Running) -> Result<(), String> {
    let ok = |s: sys::camera_status_t, what: &str| {
        if s == sys::camera_status_t::ACAMERA_OK {
            Ok(())
        } else {
            Err(format!("{what}: {}", s.0))
        }
    };
    let (id, turn) = back_camera(r.manager).ok_or("no camera")?;
    ROTATION.store(turn.rem_euclid(360) as u64, Ordering::Relaxed);
    unsafe {
        ok(
            sys::ACameraManager_openCamera(
                r.manager,
                id.as_ptr() as *const c_char,
                &mut *r._device_cbs,
                &mut r.device,
            ),
            "open",
        )?;
        if sys::AImageReader_new(
            WIDTH,
            HEIGHT,
            sys::AIMAGE_FORMATS::AIMAGE_FORMAT_YUV_420_888.0 as i32,
            2,
            &mut r.reader,
        ) != sys::media_status_t::AMEDIA_OK
        {
            return Err("image reader".into());
        }
        if sys::AImageReader_setImageListener(r.reader, &mut *r._listener)
            != sys::media_status_t::AMEDIA_OK
        {
            return Err("image listener".into());
        }
        let mut window: *mut sys::ANativeWindow = std::ptr::null_mut();
        if sys::AImageReader_getWindow(r.reader, &mut window) != sys::media_status_t::AMEDIA_OK
            || window.is_null()
        {
            return Err("reader window".into());
        }
        ok(
            sys::ACaptureSessionOutputContainer_create(&mut r.container),
            "container",
        )?;
        ok(
            sys::ACaptureSessionOutput_create(window, &mut r.output),
            "output",
        )?;
        ok(
            sys::ACaptureSessionOutputContainer_add(r.container, r.output),
            "add output",
        )?;
        ok(
            sys::ACameraOutputTarget_create(window, &mut r.target),
            "target",
        )?;
        ok(
            sys::ACameraDevice_createCaptureRequest(
                r.device,
                sys::ACameraDevice_request_template::TEMPLATE_PREVIEW,
                &mut r.request,
            ),
            "request",
        )?;
        ok(
            sys::ACaptureRequest_addTarget(r.request, r.target),
            "add target",
        )?;
        ok(
            sys::ACameraDevice_createCaptureSession(
                r.device,
                r.container,
                &*r._session_cbs,
                &mut r.session,
            ),
            "session",
        )?;
        let mut requests = [r.request];
        ok(
            sys::ACameraCaptureSession_setRepeatingRequest(
                r.session,
                std::ptr::null_mut(),
                1,
                requests.as_mut_ptr(),
                std::ptr::null_mut(),
            ),
            "repeat",
        )?;
    }
    Ok(())
}

/// Stops the camera and frees what it used; the last frame is forgotten.
pub fn stop() {
    let r = RUNNING.lock().ok().and_then(|mut g| g.take());
    if let Some(r) = r {
        unsafe {
            if !r.session.is_null() {
                sys::ACameraCaptureSession_close(r.session);
            }
            if !r.request.is_null() {
                sys::ACaptureRequest_free(r.request);
            }
            if !r.target.is_null() {
                sys::ACameraOutputTarget_free(r.target);
            }
            if !r.container.is_null() {
                sys::ACaptureSessionOutputContainer_free(r.container);
            }
            if !r.output.is_null() {
                sys::ACaptureSessionOutput_free(r.output);
            }
            if !r.device.is_null() {
                sys::ACameraDevice_close(r.device);
            }
            if !r.reader.is_null() {
                sys::AImageReader_delete(r.reader);
            }
            sys::ACameraManager_delete(r.manager);
        }
    }
    if let Ok(mut l) = LATEST.lock() {
        *l = None;
    }
}
