# Blueprint Widget Guide

This plan introduces reusable Blueprint-backed prompt-dialog widgets. Follow these rules for every widget created here:

- Put the GTK subclass and widget logic in `mod.rs`.
- Put the Blueprint template in a sibling `.blp` file.
- Use `#[derive(gtk::CompositeTemplate)]`, `#[template(file = "...")]`, `TemplateChild`, `klass.bind_template()`, and `obj.init_template()`.
- Keep widget-specific helper methods close to the widget they configure.
- Add GTK tests with `#[gtk::test]` when the widget behavior depends on template binding or GTK layout.
- Keep the shell widget in `src/ui/blueprint/prompt_dialog/`.
- Keep the plan-folder Blueprint files as Workbench design references only. Do not treat them as production code.

The prompt dialog will be split into:

- a reusable `AkhPromptDialog` window wrapper
- runtime input widgets for the supported prompt variable types
- support logic for validation, calendar popovers, and prompt submission
