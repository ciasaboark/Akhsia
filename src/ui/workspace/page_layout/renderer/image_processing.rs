//! Prepares image pixels for drawing: resizing for print and applying rendering methods.

use std::cell::{Cell, RefCell};
use std::collections::HashSet;

use relm4::gtk::prelude::*;
use relm4::gtk::{self, cairo, gio, glib};

use crate::image_render::{Raster, render};
use crate::image_support::{CachedImage, ImagePlacementV1};
use crate::state::{ImageFitModeV1, ImageFrameObjectV1, ImageRenderMethodV1};

/// How much effort drawing may spend on image processing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ImageRenderMode {
    /// PDF and print output: full resolution, finished before drawing continues.
    Print,
    /// Small previews drawn on a worker thread: screen resolution, finished before returning.
    Preview,
    /// Windows the user is looking at: screen resolution, processed in the background.
    Interactive,
    /// Tiny overview pictures: images are drawn as they are, with no rendering method applied.
    Thumbnail,
    /// Overview pictures too tiny to read: like a thumbnail, with bars in place of the text of tables.
    Overview,
}

thread_local! {
    static MODE: Cell<ImageRenderMode> = const { Cell::new(ImageRenderMode::Print) };
    static PROCESSED: RefCell<Vec<(String, cairo::ImageSurface)>> = const { RefCell::new(Vec::new()) };
    static RESIZED: RefCell<Vec<(String, cairo::ImageSurface)>> = const { RefCell::new(Vec::new()) };
    static PENDING: RefCell<HashSet<String>> = RefCell::new(HashSet::new());
    /// Set when a draw had to show an image plainly because its processing was still running.
    static DEFERRED_SEEN: Cell<bool> = const { Cell::new(false) };
    /// Counts finished background processing jobs, so cached drawings made earlier can be redone.
    static COMPLETED_JOBS: Cell<u64> = const { Cell::new(0) };
}

/// Returns whether any image was drawn plainly since the last call, then forgets it.
pub(crate) fn take_deferred_flag() -> bool {
    DEFERRED_SEEN.with(|flag| flag.replace(false))
}

/// Returns a number that changes each time a background image job finishes.
pub(crate) fn completed_jobs() -> u64 {
    COMPLETED_JOBS.with(Cell::get)
}

/// Processed bitmaps kept for every thread together, so a page's thumbnail, the viewer and a
/// PDF export all reuse one result instead of each making their own.
static SHARED: std::sync::Mutex<Vec<(String, std::sync::Arc<Raster>)>> = std::sync::Mutex::new(Vec::new());
/// One lock per image being processed, so two threads asking for it wait instead of both working.
static KEY_LOCKS: std::sync::Mutex<Vec<(String, std::sync::Arc<std::sync::Mutex<()>>)>> =
    std::sync::Mutex::new(Vec::new());
/// Memory the shared bitmaps may use together.
const SHARED_BYTE_LIMIT: usize = 300 * 1024 * 1024;
/// Resolutions on screen previews are rounded up to, so zooming reuses earlier results.
const PREVIEW_DPI_STEPS: [f64; 6] = [96.0, 150.0, 200.0, 300.0, 450.0, 600.0];

fn shared_get(key: &str) -> Option<std::sync::Arc<Raster>> {
    let shared = SHARED.lock().ok()?;
    shared.iter().find(|(candidate, _)| candidate == key).map(|(_, raster)| raster.clone())
}

fn shared_put(key: &str, raster: std::sync::Arc<Raster>) {
    let Ok(mut shared) = SHARED.lock() else { return };
    shared.retain(|(candidate, _)| candidate != key);
    shared.push((key.to_string(), raster));
    while shared.len() > 1 && shared.iter().map(|(_, raster)| raster.rgba.len()).sum::<usize>() > SHARED_BYTE_LIMIT {
        shared.remove(0);
    }
}

/// Processes a bitmap once per key, however many threads ask for it at the same time.
fn render_shared(key: &str, base: Raster, method: &ImageRenderMethodV1, dpi: f64) -> std::sync::Arc<Raster> {
    if let Some(hit) = shared_get(key) {
        return hit;
    }
    let lock = {
        let Ok(mut locks) = KEY_LOCKS.lock() else {
            return std::sync::Arc::new(render(base, method, dpi));
        };
        match locks.iter().find(|(candidate, _)| candidate == key) {
            Some((_, lock)) => lock.clone(),
            None => {
                let lock = std::sync::Arc::new(std::sync::Mutex::new(()));
                locks.push((key.to_string(), lock.clone()));
                if locks.len() > 64 {
                    locks.remove(0);
                }
                lock
            }
        }
    };
    let _guard = lock.lock();
    if let Some(hit) = shared_get(key) {
        return hit;
    }
    let done = std::sync::Arc::new(render(base, method, dpi));
    shared_put(key, done.clone());
    done
}

/// Number of processed or resized images kept in memory.
const CACHE_LIMIT: usize = 6;
/// Largest processed image, in pixels, before the resolution is lowered.
const MAX_PROCESSED_PIXELS: f64 = 25_000_000.0;
/// Resolution that Normal images are kept at in PDF and print output.
///
/// Twice the default output resolution keeps the image sharp while a photo that is far larger
/// than its frame no longer fills the file with pixels nobody can see.
const NORMAL_KEEP_DPI: f64 = 2.0 * crate::state::DEFAULT_IMAGE_RENDER_DPI as f64;
/// A source this much larger than the wanted size is resized; anything closer is left alone.
const RESIZE_THRESHOLD: f64 = 1.25;

/// Restores the previous render mode when dropped.
pub(crate) struct ModeGuard(ImageRenderMode);

impl Drop for ModeGuard {
    fn drop(&mut self) {
        MODE.with(|mode| mode.set(self.0));
    }
}

/// Switches the render mode until the returned guard is dropped.
pub(crate) fn enter_mode(next: ImageRenderMode) -> ModeGuard {
    ModeGuard(MODE.with(|mode| mode.replace(next)))
}

/// Returns the mode for rendering a page bitmap on the current thread.
pub(crate) fn bitmap_mode() -> ImageRenderMode {
    if gtk::is_initialized_main_thread() {
        ImageRenderMode::Interactive
    } else {
        ImageRenderMode::Preview
    }
}

/// Whether what is drawn on this thread now is an overview picture too tiny to read.
pub(crate) fn drawing_overview() -> bool {
    current_mode() == ImageRenderMode::Overview
}

fn current_mode() -> ImageRenderMode {
    MODE.with(Cell::get)
}

/// Converts a Cairo surface to straight RGBA pixels.
pub(crate) fn surface_to_raster(surface: &mut cairo::ImageSurface) -> Option<Raster> {
    surface.flush();
    let (width, height, stride) = (surface.width() as usize, surface.height() as usize, surface.stride() as usize);
    let data = surface.data().ok()?;
    let mut rgba = Vec::with_capacity(width * height * 4);
    for row in 0..height {
        for pixel in data[row * stride..row * stride + width * 4].chunks_exact(4) {
            // Cairo stores premultiplied BGRA on little-endian machines.
            let alpha = u32::from(pixel[3]);
            let unmultiply = |value: u8| -> u8 {
                if alpha == 0 { 0 } else { ((u32::from(value) * 255 + alpha / 2) / alpha).min(255) as u8 }
            };
            rgba.extend_from_slice(&[unmultiply(pixel[2]), unmultiply(pixel[1]), unmultiply(pixel[0]), pixel[3]]);
        }
    }
    Some(Raster { width: width as u32, height: height as u32, rgba })
}

/// Returns an independent copy of a surface.
fn copy_surface(source: &cairo::ImageSurface) -> Option<cairo::ImageSurface> {
    let copy = cairo::ImageSurface::create(cairo::Format::ARgb32, source.width(), source.height()).ok()?;
    {
        let cr = cairo::Context::new(&copy).ok()?;
        cr.set_source_surface(source, 0.0, 0.0).ok()?;
        cr.set_operator(cairo::Operator::Source);
        cr.paint().ok()?;
    }
    Some(copy)
}

/// Converts straight RGBA pixels to a Cairo surface.
pub(crate) fn raster_to_surface(raster: &Raster) -> Option<cairo::ImageSurface> {
    let stride = cairo::Format::ARgb32.stride_for_width(raster.width).ok()? as usize;
    let mut data = vec![0u8; stride * raster.height as usize];
    for (row, pixels) in raster.rgba.chunks_exact(raster.width as usize * 4).enumerate() {
        for (column, pixel) in pixels.chunks_exact(4).enumerate() {
            let alpha = u32::from(pixel[3]);
            let premultiply = |value: u8| -> u8 { ((u32::from(value) * alpha + 127) / 255) as u8 };
            let at = row * stride + column * 4;
            data[at..at + 4].copy_from_slice(&[premultiply(pixel[2]), premultiply(pixel[1]), premultiply(pixel[0]), pixel[3]]);
        }
    }
    cairo::ImageSurface::create_for_data(data, cairo::Format::ARgb32, raster.width as i32, raster.height as i32, stride as i32).ok()
}

fn remember(cache: &'static std::thread::LocalKey<RefCell<Vec<(String, cairo::ImageSurface)>>>, key: String, surface: cairo::ImageSurface) {
    cache.with(|cache| {
        let mut cache = cache.borrow_mut();
        cache.retain(|(candidate, _)| *candidate != key);
        cache.push((key, surface));
        if cache.len() > CACHE_LIMIT {
            cache.remove(0);
        }
    });
}

fn recall(cache: &'static std::thread::LocalKey<RefCell<Vec<(String, cairo::ImageSurface)>>>, key: &str) -> Option<cairo::ImageSurface> {
    cache.with(|cache| cache.borrow().iter().find(|(candidate, _)| candidate == key).map(|(_, surface)| surface.clone()))
}

/// Returns the surface to paint for a Normal image.
///
/// In PDF and print output an image much larger than its frame is resized first, so the file
/// carries the pixels the frame can show and not every pixel of the original.
pub(crate) fn normal_surface(cached: &CachedImage, placement: &ImagePlacementV1) -> cairo::ImageSurface {
    if current_mode() != ImageRenderMode::Print {
        return cached.surface.clone();
    }
    let wanted_width = (placement.width / 72.0 * NORMAL_KEEP_DPI).ceil().max(1.0);
    let source_width = f64::from(cached.surface.width());
    if source_width <= wanted_width * RESIZE_THRESHOLD {
        return cached.surface.clone();
    }
    let ratio = wanted_width / source_width;
    let wanted_height = (f64::from(cached.surface.height()) * ratio).round().max(1.0);
    let key = format!("{:p}|{wanted_width}x{wanted_height}", cached.surface.to_raw_none());
    if let Some(hit) = recall(&RESIZED, &key) {
        return hit;
    }
    // Pixel access needs a surface nothing else refers to, so read from a private copy.
    let Some(mut source) = copy_surface(&cached.surface) else {
        return cached.surface.clone();
    };
    let Some(raster) = surface_to_raster(&mut source) else {
        return cached.surface.clone();
    };
    let Some(image) = image::RgbaImage::from_raw(raster.width, raster.height, raster.rgba) else {
        return cached.surface.clone();
    };
    let resized = image::imageops::resize(&image, wanted_width as u32, wanted_height as u32, image::imageops::FilterType::Lanczos3);
    let Some(surface) = raster_to_surface(&Raster { width: resized.width(), height: resized.height(), rgba: resized.into_raw() }) else {
        return cached.surface.clone();
    };
    remember(&RESIZED, key, surface.clone());
    surface
}

/// What drawing a processed image needs to know about where it goes.
pub(crate) struct ProcessedImageRequest<'a> {
    pub(crate) frame: &'a ImageFrameObjectV1,
    pub(crate) cached: &'a CachedImage,
    pub(crate) source_key: &'a str,
    /// Size of the frame in points.
    pub(crate) width: f64,
    pub(crate) height: f64,
    /// Where the image sits inside the frame, in points.
    pub(crate) placement: &'a ImagePlacementV1,
    /// Device pixels per point of the context being drawn to.
    pub(crate) device_scale: f64,
}

/// Returns the processed image covering the whole frame, or `None` while it is still being made.
pub(crate) fn processed_surface(request: &ProcessedImageRequest) -> Option<cairo::ImageSurface> {
    let frame = request.frame;
    let mode = current_mode();
    if frame.render.method == ImageRenderMethodV1::Normal
        || request.width <= 0.0
        || request.height <= 0.0
        || matches!(mode, ImageRenderMode::Thumbnail | ImageRenderMode::Overview)
    {
        return None;
    }
    let chosen_dpi = f64::from(frame.render.dpi.clamp(72, 1200));
    let mut dpi = match mode {
        ImageRenderMode::Print => chosen_dpi,
        _ => {
            let wanted = (72.0 * request.device_scale).clamp(96.0, chosen_dpi);
            PREVIEW_DPI_STEPS.iter().copied().find(|step| *step >= wanted).unwrap_or(wanted).min(chosen_dpi)
        }
    };
    let pixels = |dpi: f64| ((request.width / 72.0 * dpi).ceil().max(1.0), (request.height / 72.0 * dpi).ceil().max(1.0));
    let (mut width_px, mut height_px) = pixels(dpi);
    if width_px * height_px > MAX_PROCESSED_PIXELS {
        dpi *= (MAX_PROCESSED_PIXELS / (width_px * height_px)).sqrt();
        (width_px, height_px) = pixels(dpi);
    }
    let key = format!(
        "{}|{width_px}x{height_px}|{:?}|{:?}|{dpi:.1}|{:.2}x{:.2}",
        request.source_key, frame.fit_mode, frame.render.method, request.width, request.height
    );
    if let Some(hit) = recall(&PROCESSED, &key) {
        return Some(hit);
    }
    // Another thread, or an earlier page, may already have made it.
    if let Some(done) = shared_get(&key) {
        let surface = raster_to_surface(&done)?;
        remember(&PROCESSED, key, surface.clone());
        return Some(surface);
    }
    let base = rasterize_for_processing(request, width_px as i32, height_px as i32)?;
    let method = frame.render.method.clone();
    if mode != ImageRenderMode::Interactive {
        let done = render_shared(&key, base, &method, dpi);
        let surface = raster_to_surface(&done)?;
        remember(&PROCESSED, key, surface.clone());
        return Some(surface);
    }
    DEFERRED_SEEN.with(|flag| flag.set(true));
    if PENDING.with(|pending| !pending.borrow_mut().insert(key.clone())) {
        return None;
    }
    // Processing a large image takes long enough to notice, so it runs off the main thread and
    // the image is drawn plainly until it is ready.
    let worker_key = key.clone();
    let handle = gio::spawn_blocking(move || render_shared(&worker_key, base, &method, dpi));
    glib::spawn_future_local(async move {
        if let Ok(done) = handle.await {
            if let Some(surface) = raster_to_surface(&done) {
                remember(&PROCESSED, key.clone(), surface);
            }
        }
        PENDING.with(|pending| pending.borrow_mut().remove(&key));
        COMPLETED_JOBS.with(|count| count.set(count.get() + 1));
        queue_draw_everywhere();
    });
    None
}

/// Draws the image with its fit into a frame-sized bitmap, ready to be processed.
fn rasterize_for_processing(request: &ProcessedImageRequest, width_px: i32, height_px: i32) -> Option<Raster> {
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width_px, height_px).ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        cr.scale(f64::from(width_px) / request.width, f64::from(height_px) / request.height);
        cr.translate(request.placement.x, request.placement.y);
        let source = &request.cached.surface;
        cr.scale(
            request.placement.width / f64::from(source.width()),
            request.placement.height / f64::from(source.height()),
        );
        let pattern = cairo::SurfacePattern::create(source);
        pattern.set_filter(cairo::Filter::Good);
        cr.set_source(&pattern).ok()?;
        cr.paint().ok()?;
    }
    surface_to_raster(&mut surface)
}

/// An image frame's image and the size it is placed at, for the dialog's before and after view.
#[derive(Clone)]
pub(crate) struct PreviewSource {
    pub(crate) cached: std::rc::Rc<CachedImage>,
    /// Frame size in points.
    pub(crate) frame_width: f64,
    pub(crate) frame_height: f64,
    pub(crate) fit: ImageFitModeV1,
}

/// Draws the frame's image into a bitmap with the frame centered in it, `scale` pixels per point.
pub(crate) fn preview_base(source: &PreviewSource, width_px: i32, height_px: i32, scale: f64) -> Option<Raster> {
    let placement = crate::image_support::fit_image_to_frame(
        source.fit,
        source.frame_width,
        source.frame_height,
        source.cached.width,
        source.cached.height,
    );
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width_px, height_px).ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        cr.translate(
            f64::from(width_px) / 2.0 - source.frame_width * scale / 2.0,
            f64::from(height_px) / 2.0 - source.frame_height * scale / 2.0,
        );
        cr.scale(scale, scale);
        cr.rectangle(0.0, 0.0, source.frame_width, source.frame_height);
        cr.clip();
        cr.translate(placement.x, placement.y);
        let image = &source.cached.surface;
        cr.scale(placement.width / f64::from(image.width()), placement.height / f64::from(image.height()));
        let pattern = cairo::SurfacePattern::create(image);
        pattern.set_filter(cairo::Filter::Good);
        cr.set_source(&pattern).ok()?;
        cr.paint().ok()?;
    }
    surface_to_raster(&mut surface)
}

/// Asks every drawing area in every window to redraw, so a finished image shows up.
fn queue_draw_everywhere() {
    fn walk(widget: &gtk::Widget) {
        if let Some(area) = widget.downcast_ref::<gtk::DrawingArea>() {
            area.queue_draw();
        }
        let mut child = widget.first_child();
        while let Some(current) = child {
            walk(&current);
            child = current.next_sibling();
        }
    }
    for window in gtk::Window::list_toplevels() {
        walk(&window);
    }
}

/// Paints a frame's image through its rendering method; returns false when the plain image should
/// be drawn instead, because the method is Normal or the processed image is not ready yet.
pub(crate) fn paint_processed(
    cr: &cairo::Context,
    frame: &ImageFrameObjectV1,
    cached: &CachedImage,
    source_key: &str,
    (x, y, width, height): (f64, f64, f64, f64),
    placement: &ImagePlacementV1,
    opacity: f64,
) -> bool {
    if frame.render.method == ImageRenderMethodV1::Normal {
        return false;
    }
    let device_scale = {
        let matrix = cr.matrix();
        (matrix.xx() * matrix.xx() + matrix.yx() * matrix.yx()).sqrt()
    };
    let request = ProcessedImageRequest { frame, cached, source_key, width, height, placement, device_scale };
    let Some(processed) = processed_surface(&request) else {
        return false;
    };
    let (pixels_wide, pixels_high) = (f64::from(processed.width()), f64::from(processed.height()));
    let _ = cr.save();
    cr.rectangle(x, y, width, height);
    cr.clip();
    cr.translate(x, y);
    cr.scale(width / pixels_wide, height / pixels_high);
    let pattern = cairo::SurfacePattern::create(&processed);
    // Printed dots stay crisp when magnified; shrinking smooths them instead.
    let magnification = device_scale * width / pixels_wide;
    pattern.set_filter(if magnification >= 1.0 { cairo::Filter::Nearest } else { cairo::Filter::Good });
    let _ = cr.set_source(&pattern);
    let _ = cr.paint_with_alpha(opacity);
    let _ = cr.restore();
    let _ = pixels_high;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{HalftoneParamsV1, ImageRenderV1, ImageSourceV1};

    fn big_image(width: i32, height: i32) -> CachedImage {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width, height).expect("surface");
        {
            let cr = cairo::Context::new(&surface).expect("context");
            cr.set_source_rgb(0.5, 0.5, 0.5);
            cr.paint().expect("paint");
        }
        CachedImage { width: width as u32, height: height as u32, surface }
    }

    fn frame(method: ImageRenderMethodV1) -> ImageFrameObjectV1 {
        ImageFrameObjectV1 {
            asset_id: None,
            source: ImageSourceV1::Embedded { attachment_hash: "x".to_string() },
            background_color: None,
            opacity_percent: 100,
            fit_mode: Default::default(),
            render: ImageRenderV1 { method, dpi: 300 },
        }
    }

    #[test]
    fn print_output_shrinks_an_image_far_larger_than_its_frame() {
        let image = big_image(2400, 1200);
        // One inch wide asks for 600 pixels: twice 300 dpi.
        let placement = ImagePlacementV1 { x: 0.0, y: 0.0, width: 72.0, height: 36.0 };
        let surface = normal_surface(&image, &placement);
        assert_eq!(surface.width(), 600);
        assert_eq!(surface.height(), 300);
    }

    #[test]
    fn print_output_keeps_an_image_that_is_not_much_larger() {
        let image = big_image(700, 350);
        let placement = ImagePlacementV1 { x: 0.0, y: 0.0, width: 72.0, height: 36.0 };
        assert_eq!(normal_surface(&image, &placement).width(), 700);
    }

    #[test]
    fn interactive_drawing_leaves_the_image_alone() {
        let _mode = enter_mode(ImageRenderMode::Interactive);
        let image = big_image(2400, 1200);
        let placement = ImagePlacementV1 { x: 0.0, y: 0.0, width: 72.0, height: 36.0 };
        assert_eq!(normal_surface(&image, &placement).width(), 2400);
    }

    #[test]
    fn processed_images_cover_the_frame_at_the_chosen_resolution() {
        let image = big_image(100, 50);
        let placement = ImagePlacementV1 { x: 0.0, y: 0.0, width: 144.0, height: 72.0 };
        let frame = frame(ImageRenderMethodV1::Halftone(HalftoneParamsV1::default()));
        let request = ProcessedImageRequest {
            frame: &frame,
            cached: &image,
            source_key: "test",
            width: 144.0,
            height: 72.0,
            placement: &placement,
            device_scale: 1.0,
        };
        let surface = processed_surface(&request).expect("print mode finishes the image");
        // Two inches by one inch at 300 dpi.
        assert_eq!((surface.width(), surface.height()), (600, 300));
    }

    #[test]
    fn a_processed_image_is_made_once_for_every_thread_that_asks() {
        let make = || Raster { width: 4, height: 4, rgba: vec![128; 64] };
        let method = ImageRenderMethodV1::Halftone(HalftoneParamsV1::default());
        let first = render_shared("shared-test-key", make(), &method, 300.0);
        let from_another_thread = std::thread::spawn(move || {
            let method = ImageRenderMethodV1::Halftone(HalftoneParamsV1::default());
            render_shared("shared-test-key", Raster { width: 4, height: 4, rgba: vec![0; 64] }, &method, 300.0)
        })
        .join()
        .expect("worker thread should finish");
        assert!(std::sync::Arc::ptr_eq(&first, &from_another_thread));
    }
}
