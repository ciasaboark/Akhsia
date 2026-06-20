# Blueprint Widget Implementation Guide

This guide documents how to create, test, and use widgets backed by GTK Blueprint templates in this project.

## Overview

This project uses **GTK Blueprint templates** with the **relm4 framework** for UI widgets. Blueprint templates (`.blp` files) define the widget structure in XML, while Rust code handles the logic.

### Key Technologies

- **relm4 0.10**: The GTK4 wrapper framework
- **GTK4 Blueprint**: XML-based UI definition format
- **Cargo**: Build system with `gtk4` Blueprint feature for template compilation

## Prerequisites

### Dependencies in `Cargo.toml`

```toml
relm4 = { version = "0.10", features = ["macros"] }
relm4-macros = "0.10"
gtk4 = { version = "0.10", features = ["blueprint"] }
```

The `macros` feature for `relm4` is required for the `#[relm4::widget_template]` macro.
The `blueprint` feature for `gtk4` enables automatic `.blp` template compilation.

## Widget Structure

A Blueprint-backed widget consists of three files:

```
src/ui/widget_name/
├── mod.rs           # Widget implementation (Rust)
├── widget_name.blp  # Blueprint template (XML)
└── styles.css       # Optional: widget-specific CSS
```

### Example: `smoke_widget.blp`

```xml
<?xml version="1.0" encoding="UTF-8"?>
<interface>
  <template class="BlueprintSmokeTestWidget" parent="gtk::Box">
    <property name="orientation">vertical</property>
    <property name="spacing">6</property>
    <child>
      <object class="gtk::Label" id="smoke_label">
        <property name="label">Blueprint smoke test</property>
        <property name="xalign">0.0</property>
      </object>
    </child>
  </template>
</interface>
```

**Key elements:**
- `<template>`: Defines the widget class and parent type
- `class`: Must match the Rust struct name
- `parent`: GTK type the widget extends (e.g., `gtk::Box`, `gtk::Frame`)
- `<object>`: Child widgets with unique `id` attributes
- `<property>`: Widget properties (name/value pairs)

### Example: `mod.rs`

```rust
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
            let widget = BlueprintSmokeTestWidget::init(());
            assert!(widget.smoke_label.label() == "Blueprint smoke test");
        } else {
            gtk::init().unwrap();
            let widget = BlueprintSmokeTestWidget::init(());
            assert!(widget.smoke_label.label() == "Blueprint smoke test");
        }
    }
}
```

**Key elements:**
- `#[relm4::widget_template]`: Macro that generates the widget implementation
- `WidgetTemplate` trait: Implemented for the widget struct
- `view!` macro: Defines the widget view using relm4 syntax
- `#[name = "smoke_label"]`: Maps template child to Rust field
- `init(())`: Generated method to instantiate the widget

## Template File Location

**Critical:** Blueprint template paths are relative to the crate root (`CARGO_MANIFEST_DIR`).

For a widget in `src/ui/widget_name/`, the template file should be at:
```
src/ui/widget_name/widget_name.blp
```

The `#[relm4::widget_template]` macro automatically looks for the template file alongside the `mod.rs`.

## Creating a New Blueprint Widget

### Step 1: Create the directory structure

```bash
mkdir -p src/ui/my_new_widget
```

### Step 2: Create the Blueprint template

Create `src/ui/my_new_widget/my_new_widget.blp`:

```xml
<?xml version="1.0" encoding="UTF-8"?>
<interface>
  <template class="MyNewWidget" parent="gtk::Box">
    <property name="orientation">vertical</property>
    <property name="spacing">12</property>
    
    <child>
      <object class="gtk::Label" id="title_label">
        <property name="label">My New Widget</property>
        <property name="xalign">0.0</property>
        <attributes>
          <attribute name="weight" value="700"/>
        </attributes>
      </object>
    </child>
    
    <child>
      <object class="gtk::Label" id="content_label">
        <property name="label">Content goes here</property>
        <property name="xalign">0.0</property>
      </object>
    </child>
  </template>
</interface>
```

### Step 3: Create the widget implementation

Create `src/ui/my_new_widget/mod.rs`:

```rust
use gtk::prelude::*;
use relm4::prelude::*;

#[relm4::widget_template]
impl WidgetTemplate for MyNewWidget {
    view! {
        #[root]
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            set_spacing: 12,

            #[name = "title_label"]
            gtk::Label {
                set_label: "My New Widget",
                set_xalign: 0.0,
                attributes: &[pango::Attribute::new_weight(pango::Weight::Bold).unwrap()],
            }

            #[name = "content_label"]
            gtk::Label {
                set_label: "Content goes here",
                set_xalign: 0.0,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn my_new_widget_can_be_instantiated() {
        if gtk::is_initialized() {
            let widget = MyNewWidget::init(());
            assert!(widget.title_label.label() == "My New Widget");
            assert!(widget.content_label.label() == "Content goes here");
        } else {
            gtk::init().unwrap();
            let widget = MyNewWidget::init(());
            assert!(widget.title_label.label() == "My New Widget");
            assert!(widget.content_label.label() == "Content goes here");
        }
    }
}
```

### Step 4: Export the module

Add to `src/ui/mod.rs`:

```rust
mod my_new_widget;
```

### Step 5: Run tests

```bash
cargo test my_new_widget
```

## Testing Blueprint Widgets

### Unit Test Pattern

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widget_name_can_be_instantiated() {
        // Check if GTK is already initialized (from other tests)
        if gtk::is_initialized() {
            let widget = WidgetName::init(());
            // Assert widget properties
            assert!(widget.child_widget.property() == expected);
        } else {
            // Initialize GTK for testing
            gtk::init().unwrap();
            let widget = WidgetName::init(());
            assert!(widget.child_widget.property() == expected);
        }
    }
}
```

**Key points:**
- Always check `gtk::is_initialized()` before calling `gtk::init()`
- Use `WidgetName::init(())` to instantiate (not `new()` or `default()`)
- Access template children via generated fields (e.g., `widget.child_widget`)

### Running Tests

```bash
# Run all tests
cargo test

# Run tests for a specific widget
cargo test widget_name

# Run with verbose output
cargo test -- --nocapture
```

## Integration with relm4 Components

Blueprint widgets can be used inside relm4 components:

```rust
use relm4::prelude::*;

#[derive(Debug)]
pub struct AppModel {
    // ...
}

#[derive(Debug)]
pub enum AppInput {
    // ...
}

#[relm4::component]
impl Component for AppModel {
    type Init = ();
    type Input = AppInput;
    type CommandOutput = ();

    fn init(_init: Self::Init, _sender: ComponentSender<Self>) -> ComponentParts<Self> {
        let model = AppModel {};
        
        let widgets = view_output!();
        
        ComponentParts { model, widgets }
    }

    fn update(&mut self, _input: Self::Input, _sender: ComponentSender<Self>, _root: &Self::Root) {
        // Update model
    }
}
```

## Common Patterns

### Multiple Template Children

```xml
<template class="MyWidget" parent="gtk::Box">
  <property name="orientation">vertical</property>
  
  <child>
    <object class="gtk::Box" id="header_box">
      <property name="orientation">horizontal</property>
      <child>
        <object class="gtk::Label" id="header_label"/>
      </child>
    </object>
  </child>
  
  <child>
    <object class="gtk::Box" id="content_box">
      <property name="orientation">vertical</property>
      <child>
        <object class="gtk::Label" id="content_label"/>
      </child>
    </object>
  </child>
</template>
```

```rust
#[relm4::widget_template]
impl WidgetTemplate for MyWidget {
    view! {
        #[root]
        gtk::Box {
            set_orientation: gtk::Orientation::Vertical,
            
            #[name = "header_box"]
            gtk::Box {
                set_orientation: gtk::Orientation::Horizontal,
                
                #[name = "header_label"]
                gtk::Label { set_label: "Header" }
            }
            
            #[name = "content_box"]
            gtk::Box {
                set_orientation: gtk::Orientation::Vertical,
                
                #[name = "content_label"]
                gtk::Label { set_label: "Content" }
            }
        }
    }
}
```

### Custom CSS

Create `src/ui/widget_name/styles.css`:

```css
.my-widget {
    padding: 12px;
    border-radius: 6px;
    background-color: #f5f5f5;
}

.my-widget .title {
    font-weight: bold;
    font-size: 14px;
}

.my-widget .content {
    color: #333;
}
```

Apply in the template:

```xml
<template class="MyWidget" parent="gtk::Box">
  <style>
    <class name="my-widget"/>
  </style>
  <!-- ... -->
</template>
```

## Troubleshooting

### Template Not Found

**Error:** `Failed to load template: No such file or directory`

**Solution:** Ensure the `.blp` file is in the same directory as `mod.rs`.

### Widget Class Name Mismatch

**Error:** `glib::BoolError: class name "MyWidget" doesn't match template class name "DifferentName"`

**Solution:** The `class` attribute in the template must match the Rust struct name.

### Template Children Not Found

**Error:** `Template child 'child_name' not found`

**Solution:** 
1. Verify the `id` in the template matches the `#[name = "..."]` in Rust
2. Ensure the child exists in the template XML

### Build Errors with Macros

**Error:** `cannot find macro 'relm4::widget_template' in this scope`

**Solution:** Ensure `relm4` is added with the `macros` feature in `Cargo.toml`:

```toml
relm4 = { version = "0.10", features = ["macros"] }
relm4-macros = "0.10"
```

## Summary

| Element | Location | Purpose |
|---------|----------|---------|
| `.blp` file | `src/ui/widget_name/widget_name.blp` | XML template definition |
| `mod.rs` | `src/ui/widget_name/mod.rs` | Widget implementation |
| `styles.css` | `src/ui/widget_name/styles.css` | Optional CSS styling |
| `#[relm4::widget_template]` | In `mod.rs` | Macro for template binding |
| `init(())` | In `mod.rs` | Widget instantiation method |

## Verification Checklist

Before marking a Blueprint widget ticket complete:

- [ ] `.blp` file exists in correct location
- [ ] `mod.rs` uses `#[relm4::widget_template]` macro
- [ ] Template `class` matches Rust struct name
- [ ] Template `id` attributes match `#[name = "..."]` in Rust
- [ ] `cargo build` succeeds (no new errors)
- [ ] Unit test passes with `cargo test`
- [ ] Widget can be instantiated without panics
- [ ] Template children are accessible in Rust code
- [ ] Module is exported in `src/ui/mod.rs`
