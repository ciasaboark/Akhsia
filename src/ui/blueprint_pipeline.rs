//! Blueprint template pipeline setup for GTK composite templates.
//!
//! This module provides the minimal shared setup needed for Blueprint-backed
//! template widgets. It is imported by later Blueprint-backed component modules
//! to register template resources.

use relm4::gtk::prelude::*;

/// Initialize the Blueprint template pipeline.
///
/// This function should be called once during application startup to ensure
/// Blueprint templates are properly registered with GTK.
pub(crate) fn init() {
    // Template registration is handled automatically by gtk::CompositeTemplate
    // when the widget type is registered. This function exists as a placeholder
    // for any future pipeline-wide setup.
}
