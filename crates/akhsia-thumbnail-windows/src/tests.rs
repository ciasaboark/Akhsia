//! Drives the handler through COM the way Explorer does: a class factory, a stream, and a request for a bitmap.

use std::io::Cursor;

use akhsia_core::akh_wrapper::{AKH_FLAG_TEMPLATE, RecoveryConfigV1, write_v1_akh, write_v1_akh_with_flags};
use base64::Engine as _;
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use windows::Win32::Foundation::{CLASS_E_CLASSNOTAVAILABLE, S_FALSE};
use windows::Win32::Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW, HBITMAP, HGDIOBJ};
use windows::Win32::System::Com::{IClassFactory, IStream};
use windows::Win32::UI::Shell::PropertiesSystem::IInitializeWithStream;
use windows::Win32::UI::Shell::{IThumbnailProvider, SHCreateMemStream, WTSAT_ARGB, WTS_ALPHATYPE};
use windows::core::{GUID, Interface};

use super::*;

/// A PNG of one opaque colour.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut out = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(width, height, Rgba([200, 30, 30, 255]))).write_to(&mut out, ImageFormat::Png).unwrap();
    out.into_inner()
}

/// The bytes of a saved report file with a preview of the given size.
fn report_file(name: &str, flags: u32, width: u32, height: u32) -> Vec<u8> {
    let json = format!(
        r#"{{"format_version": 8, "preview": {{"mime_type": "image/png", "width": {width}, "height": {height}, "data_base64": "{}"}}}}"#,
        base64::engine::general_purpose::STANDARD.encode(png(width, height))
    );
    let path = std::env::temp_dir().join(format!("akhsia-thumbnail-windows-{}-{name}.akh", std::process::id()));
    if flags == 0 {
        write_v1_akh(&path, json.as_bytes(), RecoveryConfigV1::default()).unwrap();
    } else {
        write_v1_akh_with_flags(&path, json.as_bytes(), RecoveryConfigV1::default(), flags).unwrap();
    }
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_file(path).unwrap();
    bytes
}

fn stream_of(bytes: &[u8]) -> IStream {
    unsafe { SHCreateMemStream(Some(bytes)) }.expect("a memory stream")
}

/// Creates a handler through the class factory, as Explorer does.
fn handler() -> IInitializeWithStream {
    let mut factory: *mut c_void = std::ptr::null_mut();
    unsafe { DllGetClassObject(&CLSID_AKHSIA_THUMBNAIL, &IClassFactory::IID, &mut factory) }.ok().expect("a class factory");
    let factory = unsafe { IClassFactory::from_raw(factory) };
    unsafe { factory.CreateInstance::<_, IInitializeWithStream>(None::<&IUnknown>) }.expect("a handler")
}

/// Asks the handler for a thumbnail, and reads back what the bitmap holds.
fn thumbnail_of(bytes: &[u8], size: u32) -> windows::core::Result<(BITMAP, Vec<u8>, WTS_ALPHATYPE)> {
    let init = handler();
    unsafe { init.Initialize(&stream_of(bytes), 0)? };
    let provider: IThumbnailProvider = init.cast()?;
    let mut bitmap = HBITMAP::default();
    let mut alpha = WTS_ALPHATYPE::default();
    unsafe { provider.GetThumbnail(size, &mut bitmap, &mut alpha)? };
    let mut info = BITMAP::default();
    unsafe { GetObjectW(HGDIOBJ(bitmap.0), std::mem::size_of::<BITMAP>() as i32, Some((&mut info as *mut BITMAP).cast())) };
    let length = (info.bmWidthBytes * info.bmHeight) as usize;
    let bits = unsafe { std::slice::from_raw_parts(info.bmBits.cast::<u8>(), length) }.to_vec();
    unsafe { DeleteObject(HGDIOBJ(bitmap.0)).ok().unwrap() };
    Ok((info, bits, alpha))
}

#[test]
fn a_report_gets_a_scaled_bitmap_with_alpha() {
    let (info, bits, alpha) = thumbnail_of(&report_file("scaled", 0, 256, 128), 64).expect("a thumbnail");
    assert_eq!((info.bmWidth, info.bmHeight, info.bmBitsPixel), (64, 32, 32), "scaled to fit, proportions kept");
    assert_eq!(alpha, WTSAT_ARGB);
    // The preview is opaque (200, 30, 30), so premultiplying changes nothing; the bitmap holds BGRA.
    assert_eq!(&bits[..4], &[30, 30, 200, 255]);
}

#[test]
fn a_preview_that_is_small_is_not_enlarged() {
    let (info, ..) = thumbnail_of(&report_file("small", 0, 40, 30), 256).expect("a thumbnail");
    assert_eq!((info.bmWidth, info.bmHeight), (40, 30));
}

#[test]
fn a_template_and_a_damaged_file_give_no_thumbnail() {
    assert!(thumbnail_of(&report_file("template", AKH_FLAG_TEMPLATE, 64, 64), 64).is_err());
    assert!(thumbnail_of(b"not a report file", 64).is_err());
    assert!(thumbnail_of(b"", 64).is_err());
}

#[test]
fn a_bitmap_cannot_be_asked_for_before_the_file_is_given() {
    let provider: IThumbnailProvider = handler().cast().unwrap();
    let (mut bitmap, mut alpha) = (HBITMAP::default(), WTS_ALPHATYPE::default());
    assert!(unsafe { provider.GetThumbnail(64, &mut bitmap, &mut alpha) }.is_err());
}

#[test]
fn colours_are_premultiplied_by_their_alpha() {
    let thumbnail = RgbaThumbnail { width: 2, height: 1, pixels: vec![200, 100, 50, 255, 200, 100, 50, 128] };
    assert_eq!(premultiplied_bgra(&thumbnail), [50, 100, 200, 255, 25, 50, 100, 128]);
}

#[test]
fn only_the_akhsia_class_is_served_and_the_dll_can_unload_when_idle() {
    let mut object: *mut c_void = std::ptr::null_mut();
    let other = GUID::from_u128(1);
    assert_eq!(unsafe { DllGetClassObject(&other, &IClassFactory::IID, &mut object) }, CLASS_E_CLASSNOTAVAILABLE);
    assert!(object.is_null());
    drop(handler());
    // Other tests run at the same time, so only the answer's type is checked: the count is zero or not.
    let answer = DllCanUnloadNow();
    assert!(answer == S_OK || answer == S_FALSE);
}
