//! What Akhsia and the thumbnailers of every operating system have in common.
//!
//! - [`akh_wrapper`]: the container that a report file is saved in, with its checksums and recovery data.
//! - [`thumbnail`]: the thumbnail of a report file, made from the preview that is saved in it.
//!
//! The crate has no user interface and no operating system code. Each platform adds a thin front end that turns a
//! file manager's request into a call here and the result into what that file manager wants: a PNG file for the
//! Freedesktop thumbnailers, a bitmap for a Windows thumbnail handler, an image for a macOS Quick Look generator.

pub mod akh_wrapper;
pub mod thumbnail;
