//! The thumbnail handler that shows a report's preview as the icon of its `.akh` file in Windows Explorer.
//!
//! Explorer loads this DLL into its thumbnail host process (`dllhost.exe`), hands it the file as a stream, and asks for
//! a bitmap of a given size. The work of reading the preview and scaling it is done by `akhsia-core`, the same code
//! that the thumbnailers of other platforms use. This file only translates between COM and that code.
//!
//! The handler is registered per user, under `HKCU\Software\Classes`; see `scripts/register-windows-thumbnails.ps1`
//! and the installer.
#![cfg(windows)]

use std::cell::RefCell;
use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicUsize, Ordering};

use akhsia_core::thumbnail::{RgbaThumbnail, thumbnail_rgba_from_bytes};
use windows::Win32::Foundation::{
    CLASS_E_CLASSNOTAVAILABLE, CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_OUTOFMEMORY, E_POINTER, S_FALSE, S_OK,
};
use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS, HBITMAP};
use windows::Win32::System::Com::{IClassFactory, IClassFactory_Impl, IStream, STATSTG, STATFLAG_NONAME};
use windows::Win32::UI::Shell::PropertiesSystem::{IInitializeWithStream, IInitializeWithStream_Impl};
use windows::Win32::UI::Shell::{IThumbnailProvider, IThumbnailProvider_Impl, WTSAT_ARGB, WTS_ALPHATYPE};
use windows::core::{BOOL, GUID, HRESULT, IUnknown, Interface, Ref, Result, implement};

/// The class id of the handler. It is written to the registry by the installer, and must not change.
pub const CLSID_AKHSIA_THUMBNAIL: GUID = GUID::from_u128(0xB7E3C5A2_4D18_4F6B_9A3E_2C8F51D07E96);

/// A report file larger than this is not read: a preview-bearing report is far smaller, and a thumbnail host must not
/// be made to hold a huge file in memory.
const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// How many objects of this DLL are alive, plus the locks that clients hold, so that Windows knows when it may unload it.
static LIVE_OBJECTS: AtomicUsize = AtomicUsize::new(0);

/// Counts one live object for as long as it exists.
struct Alive;

impl Alive {
    fn new() -> Self {
        LIVE_OBJECTS.fetch_add(1, Ordering::SeqCst);
        Self
    }
}

impl Drop for Alive {
    fn drop(&mut self) {
        LIVE_OBJECTS.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Reads a whole stream. A thumbnail host gives the file as a stream, never as a path.
fn read_stream(stream: &IStream) -> Result<Vec<u8>> {
    let mut status = STATSTG::default();
    unsafe { stream.Stat(&mut status, STATFLAG_NONAME)? };
    if status.cbSize > MAX_FILE_BYTES {
        return Err(E_FAIL.into());
    }
    let mut bytes = Vec::with_capacity(usize::try_from(status.cbSize).map_err(|_| E_OUTOFMEMORY)?);
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let mut read = 0u32;
        // S_FALSE and S_OK both report how much was read; zero bytes is the end of the stream.
        unsafe { stream.Read(chunk.as_mut_ptr().cast(), chunk.len() as u32, Some(&mut read)).ok()? };
        if read == 0 {
            return Ok(bytes);
        }
        bytes.extend_from_slice(&chunk[..read as usize]);
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(E_FAIL.into());
        }
    }
}

/// Turns straight RGBA pixels into the premultiplied BGRA that a 32-bit bitmap with alpha holds.
fn premultiplied_bgra(thumbnail: &RgbaThumbnail) -> Vec<u8> {
    let mut out = Vec::with_capacity(thumbnail.pixels.len());
    for pixel in thumbnail.pixels.chunks_exact(4) {
        let alpha = u32::from(pixel[3]);
        let scale = |channel: u8| ((u32::from(channel) * alpha + 127) / 255) as u8;
        out.extend_from_slice(&[scale(pixel[2]), scale(pixel[1]), scale(pixel[0]), pixel[3]]);
    }
    out
}

/// Makes a 32-bit top-down bitmap of the pixels. The caller owns the bitmap and must delete it.
fn bitmap_from(thumbnail: &RgbaThumbnail) -> Result<HBITMAP> {
    let width = i32::try_from(thumbnail.width).map_err(|_| E_INVALIDARG)?;
    let height = i32::try_from(thumbnail.height).map_err(|_| E_INVALIDARG)?;
    let header = BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
        biWidth: width,
        // A negative height makes the rows run from the top, as the pixels do.
        biHeight: -height,
        biPlanes: 1,
        biBitCount: 32,
        biCompression: BI_RGB.0,
        ..Default::default()
    };
    let info = BITMAPINFO { bmiHeader: header, ..Default::default() };
    let mut bits: *mut c_void = std::ptr::null_mut();
    let bitmap = unsafe { CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)? };
    if bits.is_null() {
        return Err(E_OUTOFMEMORY.into());
    }
    let pixels = premultiplied_bgra(thumbnail);
    unsafe { std::ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len()) };
    Ok(bitmap)
}

/// The thumbnail handler: Explorer gives it a file as a stream, then asks for a bitmap of it.
#[implement(IInitializeWithStream, IThumbnailProvider)]
struct ThumbnailProvider {
    /// The bytes of the file, once Explorer has handed the stream over.
    file: RefCell<Option<Vec<u8>>>,
    _alive: Alive,
}

impl ThumbnailProvider {
    fn new() -> Self {
        Self { file: RefCell::new(None), _alive: Alive::new() }
    }
}

impl IInitializeWithStream_Impl for ThumbnailProvider_Impl {
    fn Initialize(&self, stream: Ref<'_, IStream>, _mode: u32) -> Result<()> {
        // A panic must never cross into Explorer's process.
        let bytes = catch_unwind(AssertUnwindSafe(|| {
            let stream = stream.ok()?;
            read_stream(stream)
        }))
        .map_err(|_| windows::core::Error::from(E_FAIL))??;
        *self.file.borrow_mut() = Some(bytes);
        Ok(())
    }
}

impl IThumbnailProvider_Impl for ThumbnailProvider_Impl {
    fn GetThumbnail(&self, size: u32, bitmap: *mut HBITMAP, alpha: *mut WTS_ALPHATYPE) -> Result<()> {
        if bitmap.is_null() || alpha.is_null() {
            return Err(E_POINTER.into());
        }
        let made = catch_unwind(AssertUnwindSafe(|| {
            let file = self.file.borrow();
            let file = file.as_ref().ok_or(windows::core::Error::from(E_FAIL))?;
            // A report without a preview, a template or a damaged file gives no thumbnail: Explorer then shows the
            // ordinary icon of the file type.
            let thumbnail = thumbnail_rgba_from_bytes(file, size).map_err(|_| windows::core::Error::from(E_FAIL))?;
            bitmap_from(&thumbnail)
        }))
        .map_err(|_| windows::core::Error::from(E_FAIL))??;
        unsafe {
            *bitmap = made;
            *alpha = WTSAT_ARGB;
        }
        Ok(())
    }
}

/// Makes thumbnail handlers for Windows.
#[implement(IClassFactory)]
struct ClassFactory {
    _alive: Alive,
}

impl IClassFactory_Impl for ClassFactory_Impl {
    fn CreateInstance(&self, outer: Ref<'_, IUnknown>, iid: *const GUID, object: *mut *mut c_void) -> Result<()> {
        if iid.is_null() || object.is_null() {
            return Err(E_POINTER.into());
        }
        unsafe { *object = std::ptr::null_mut() };
        if !outer.is_null() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let provider: IInitializeWithStream = ThumbnailProvider::new().into();
        unsafe { provider.query(iid, object).ok() }
    }

    fn LockServer(&self, lock: BOOL) -> Result<()> {
        if lock.as_bool() {
            LIVE_OBJECTS.fetch_add(1, Ordering::SeqCst);
        } else {
            LIVE_OBJECTS.fetch_sub(1, Ordering::SeqCst);
        }
        Ok(())
    }
}

/// Hands out the class factory for the handler. Windows calls this to create the handler.
///
/// # Safety
/// Called by COM with valid pointers, or null ones that are refused.
#[unsafe(no_mangle)]
pub unsafe extern "system" fn DllGetClassObject(clsid: *const GUID, iid: *const GUID, object: *mut *mut c_void) -> HRESULT {
    if clsid.is_null() || iid.is_null() || object.is_null() {
        return E_POINTER;
    }
    unsafe { *object = std::ptr::null_mut() };
    if unsafe { *clsid } != CLSID_AKHSIA_THUMBNAIL {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    let factory: IClassFactory = ClassFactory { _alive: Alive::new() }.into();
    unsafe { factory.query(iid, object) }
}

/// Tells Windows whether the DLL may be unloaded: when nothing of it is alive.
#[unsafe(no_mangle)]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if LIVE_OBJECTS.load(Ordering::SeqCst) == 0 { S_OK } else { S_FALSE }
}

#[cfg(test)]
mod tests;
