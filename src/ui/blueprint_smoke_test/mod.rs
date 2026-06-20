//! Blueprint template smoke test widget.
//!
//! This module provides a minimal Blueprint-backed widget that exercises
//! the new template pipeline. It is used by unit tests to verify that
//! Blueprint templates compile and load correctly.

use gtk::prelude::*;
use relm4::prelude::*;

#[relm4::widget_template]
impl WidgetTemplate for BlueprintSmokeTestWidget {
    view! {
        #[root]
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_spacing: 6,
            set_margin_all: 6,

            #[name = "smoke_label"]
            gtk::Label {
                set_label: "Blueprint smoke test",
                set_xalign: 0.0,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blueprint_smoke_widget_can_be_instantiated() {
        // Check if GTK is already initialized
        if gtk::is_initialized() {
            // GTK is already initialized, just test the widget creation
            let widget = BlueprintSmokeTestWidget::init(());
            assert!(widget.smoke_label.label() == "Blueprint smoke test");
        } else {
            // Initialize GTK for testing
            gtk::init().unwrap();
            let widget = BlueprintSmokeTestWidget::init(());
            assert!(widget.smoke_label.label() == "Blueprint smoke test");
        }
    }
}
