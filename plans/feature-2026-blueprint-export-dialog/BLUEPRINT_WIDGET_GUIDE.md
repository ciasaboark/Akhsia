# Blueprint Widget Guide

This plan introduces reusable Blueprint-backed export-dialog widgets. Follow these rules for every widget created here:

- Put the GTK subclass and widget logic in `mod.rs`.
- Put the Blueprint template in a sibling `.blp` file.
- Use `#[derive(gtk::CompositeTemplate)]`, `#[template(file = "...")]`, `TemplateChild`, `klass.bind_template()`, and `obj.init_template()`.
- Keep widget-specific helper methods close to the widget they configure.
- Add GTK tests with `#[gtk::test]` when the widget behavior depends on template binding or GTK layout.
- Keep the shell widget in `src/ui/blueprint/export_dialog/`.
- Keep the layout reference file in `plans/feature-2026-blueprint-export-dialog/export_dialog_base.blp` as a design aid only. Do not treat it as production code.

The later tickets in this plan will split the shell into:

- a reusable `AkhExportDialog` window wrapper
- a CSV config panel widget
- an XLSX config panel widget
- support widgets for overwrite confirmation and export failure feedback
