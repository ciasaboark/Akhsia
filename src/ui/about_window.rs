use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;
use serde::Deserialize;

use crate::i18n::trc;
use crate::ui::blueprint::error_dialog::AkhErrorDialog;

/// The Akhsia home page, which the About window and the update notice link to.
pub(crate) const AKHSIA_WEBSITE_URL: &str = "https://apps.phobotic.io/akhsia/";
/// The user manual on the documentation site, which Help › Manual opens.
const MANUAL_URL: &str = "https://apps.phobotic.io/akhsia/docs/manual/index.html";
const ABOUT_WINDOW_WIDTH: i32 = 400;
const ABOUT_WINDOW_HEIGHT: i32 = 640;
/// The app icon of nightly and alpha builds.
const NIGHTLY_APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/app_new_nightly.png");
const BETA_APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/app_new_beta.png");
const STABLE_APP_ICON_BYTES: &[u8] = include_bytes!("../../assets/app_new.png");
const CREDITS_JSON: &str = include_str!("../generated/about_credits.json");
const APP_LICENSE_TEXT: &str = include_str!("../../LICENSE.md");

/// Stores one license text section shown under a dependency credit card.
#[derive(Clone, Debug, Deserialize)]
struct CreditLicenseText {
    /// SPDX-style or crate-provided license name.
    name: String,
    /// Full license text, or generated cargo-about notice text for license files.
    text: String,
}

/// Stores one third-party library credit shown in the About window.
#[derive(Clone, Debug, Deserialize)]
struct LibraryCredit {
    /// Published crate or library name.
    name: String,
    /// Version string included in the application build.
    version: String,
    /// Declared license expression for the library.
    license: String,
    /// License texts associated with the declared license expression.
    license_texts: Vec<CreditLicenseText>,
}

/// Stores one bundled asset, a font family or an icon, shown in the About window.
#[derive(Clone, Debug)]
struct FontCredit {
    /// What is shown in the title row.
    name: String,
    /// The filenames bundled for it.
    files: Vec<String>,
    /// License texts associated with the bundled font family.
    license_texts: Vec<CreditLicenseText>,
}

/// Generated bundled font metadata written by the build script.
#[derive(Clone, Debug)]
struct BundledFontCredit {
    /// Font family folder name written by build.rs.
    name: &'static str,
    /// Font filenames collected from that family folder.
    files: &'static [&'static str],
    /// License file name discovered for that family folder.
    license_name: &'static str,
    /// Full license text copied from the family folder.
    license_text: &'static str,
}

include!(env!("AKHSIA_FONT_CREDITS_RS"));

/// Something taken from elsewhere: an icon, as recorded in `resources/icons/third-party`, or data.
struct AssetCredit {
    name: &'static str,
    file: &'static str,
    source: &'static str,
    license_text: &'static str,
}

const ASSET_CREDITS: [AssetCredit; 4] = [
    AssetCredit {
        name: "Icon sparkles-2, Tabler Icons",
        file: "ai-sparkles-symbolic.svg",
        source: "https://github.com/tabler/tabler-icons/blob/main/icons/filled/sparkles-2.svg",
        license_text: include_str!("../../resources/icons/third-party/tabler-icons/LICENSE"),
    },
    AssetCredit {
        name: "Icon send, Tabler Icons",
        file: "ai-send-symbolic.svg",
        source: "https://github.com/tabler/tabler-icons/blob/main/icons/filled/send.svg",
        license_text: include_str!("../../resources/icons/third-party/tabler-icons/LICENSE"),
    },
    AssetCredit {
        name: "Names of SQL functions, sql-formatter",
        file: "src/sql_dialects",
        source: "https://github.com/sql-formatter-org/sql-formatter",
        license_text: include_str!("../sql_dialects/LICENSE-sql-formatter"),
    },
    AssetCredit {
        name: "Names of months and weekdays, Moment.js",
        file: "src/formatting/languages/languages.json",
        source: "https://github.com/moment/moment",
        license_text: include_str!("../formatting/languages/LICENSE-moment"),
    },
];

/// Identifies the release channel encoded in the Cargo package version.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReleaseChannel {
    /// Build made automatically from the latest changes.
    Nightly,
    /// Early internal or experimental build.
    Alpha,
    /// Pre-release build intended for broader validation.
    Beta,
    /// Normal release build with no alpha or beta prerelease marker.
    Stable,
}

/// Determines the release channel from the semantic version prerelease text.
fn release_channel() -> ReleaseChannel {
    let version = env!("CARGO_PKG_VERSION");
    if version.contains("-nightly") {
        ReleaseChannel::Nightly
    } else if version.contains("-alpha") {
        ReleaseChannel::Alpha
    } else if version.contains("-beta") {
        ReleaseChannel::Beta
    } else {
        ReleaseChannel::Stable
    }
}

/// Opens the application About window.
pub(crate) fn show_about_window(parent: &gtk::ApplicationWindow) {
    install_about_css();

    let window = gtk::Window::builder()
        .application(&relm4::main_application())
        .title(trc("about.window.title", "About Akhsia"))
        .default_width(ABOUT_WINDOW_WIDTH)
        .default_height(ABOUT_WINDOW_HEIGHT)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let header = build_child_page_header();
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);

    stack.add_named(&build_about_home(&window, &stack, &header), Some("home"));
    stack.add_named(&build_license_page(), Some("license"));
    stack.add_named(&build_credits_page(), Some("credits"));
    stack.add_named(&build_assets_page(), Some("assets"));
    stack.set_visible_child_name("home");
    header.set_visible(false);

    root.append(&header);
    root.append(&stack);
    root.set_size_request(ABOUT_WINDOW_WIDTH, ABOUT_WINDOW_HEIGHT);
    window.set_child(Some(&root));
    install_about_escape_handler(&window);
    window.present();
}

/// Builds the small internal header shown by child About pages.
fn build_child_page_header() -> gtk::Box {
    let header = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    header.add_css_class("about-child-header");
    header.set_margin_top(8);
    header.set_margin_bottom(4);
    header.set_margin_start(8);
    header.set_margin_end(8);

    let back_button = gtk::Button::from_icon_name("go-previous-symbolic");
    back_button.add_css_class("flat");
    back_button.set_tooltip_text(Some(&trc("about.back.tooltip", "Back")));
    header.append(&back_button);

    let title = gtk::Label::new(None);
    title.set_hexpand(true);
    title.set_xalign(0.5);
    title.add_css_class("heading");
    header.append(&title);

    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_size_request(34, -1);
    header.append(&spacer);
    header
}

/// Builds the About landing page with app identity and navigation cards.
fn build_about_home(
    window: &gtk::Window,
    stack: &gtk::Stack,
    header: &gtk::Box,
) -> gtk::ScrolledWindow {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    page.add_css_class("about-page");
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);

    let icon = gtk::Image::from_paintable(build_app_icon_texture().as_ref());
    icon.set_pixel_size(144);
    icon.set_vexpand(false);
    page.append(&icon);

    let app_name = gtk::Label::new(Some(&trc("about.app_name", "Akhsia")));
    app_name.add_css_class("title-1");
    page.append(&app_name);

    let author = gtk::Label::new(Some(&trc("about.author", "Jonathan Nelson")));
    author.add_css_class("heading");
    page.append(&author);

    let version = gtk::Label::new(Some(env!("CARGO_PKG_VERSION")));
    version.add_css_class("about-version-pill");
    match release_channel() {
        ReleaseChannel::Nightly | ReleaseChannel::Alpha => version.add_css_class("about-version-alpha"),
        ReleaseChannel::Beta => version.add_css_class("about-version-beta"),
        ReleaseChannel::Stable => version.add_css_class("about-version-stable"),
    }
    version.set_halign(gtk::Align::Center);
    version.set_visible(true);
    page.append(&version);

    let card_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    card_box.set_margin_top(6);
    card_box.set_hexpand(true);
    page.append(&card_box);

    card_box.append(&build_action_card(
        &trc("about.card.website", "Website"),
        "open-link-symbolic",
        {
            let window = window.clone();
            move || open_website(&window)
        },
    ));
    card_box.append(&build_navigation_card(
        &trc("about.card.credits", "Credits"),
        "go-next-symbolic",
        {
            let stack = stack.clone();
            let header = header.clone();
            move || {
                show_child_page(
                    &stack,
                    &header,
                    "credits",
                    &trc("about.card.credits", "Credits"),
                )
            }
        },
    ));
    card_box.append(&build_navigation_card(
        &trc("about.card.assets", "Assets"),
        "go-next-symbolic",
        {
            let stack = stack.clone();
            let header = header.clone();
            move || {
                show_child_page(
                    &stack,
                    &header,
                    "assets",
                    &trc("about.card.assets", "Assets"),
                )
            }
        },
    ));
    card_box.append(&build_navigation_card(
        &trc("about.card.license", "License"),
        "go-next-symbolic",
        {
            let stack = stack.clone();
            let header = header.clone();
            move || {
                show_child_page(
                    &stack,
                    &header,
                    "license",
                    &trc("about.card.license", "License"),
                )
            }
        },
    ));

    scrolled_page(&page)
}

/// The bundled app icon (PNG bytes) for this build's release channel.
pub(crate) fn app_icon_bytes() -> &'static [u8] {
    match release_channel() {
        ReleaseChannel::Nightly | ReleaseChannel::Alpha => NIGHTLY_APP_ICON_BYTES,
        ReleaseChannel::Beta => BETA_APP_ICON_BYTES,
        ReleaseChannel::Stable => STABLE_APP_ICON_BYTES,
    }
}

/// Loads the bundled app icon for About-window display.
fn build_app_icon_texture() -> Option<gtk::gdk::Texture> {
    gtk::gdk::Texture::from_bytes(&glib::Bytes::from_static(app_icon_bytes())).ok()
}

/// Builds a button-like card that invokes an action.
fn build_action_card(label: &str, icon_name: &str, action: impl Fn() + 'static) -> gtk::Button {
    let button = gtk::Button::new();
    button.add_css_class("about-card");
    button.set_hexpand(true);

    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let text = gtk::Label::new(Some(label));
    text.set_hexpand(true);
    text.set_xalign(0.0);
    row.append(&text);
    row.append(&gtk::Image::from_icon_name(icon_name));
    button.set_child(Some(&row));
    button.connect_clicked(move |_| action());
    button
}

/// Builds a navigation card that swaps the About window to a child page.
fn build_navigation_card(label: &str, icon_name: &str, action: impl Fn() + 'static) -> gtk::Button {
    build_action_card(label, icon_name, action)
}

/// Shows one child page and wires the child header back button.
fn show_child_page(stack: &gtk::Stack, header: &gtk::Box, page_name: &str, title_text: &str) {
    stack.set_visible_child_name(page_name);
    header.set_visible(true);

    if let Some(title) = header
        .first_child()
        .and_then(|button| button.next_sibling())
        .and_downcast::<gtk::Label>()
    {
        title.set_text(title_text);
    }

    if let Some(back_button) = header.first_child().and_downcast::<gtk::Button>() {
        let stack = stack.clone();
        let header = header.clone();
        back_button.connect_clicked(move |_| {
            stack.set_visible_child_name("home");
            header.set_visible(false);
        });
    }
}

/// Opens the documentation URL using the platform default browser.
fn open_website(parent: &gtk::Window) {
    if let Err(error) = crate::platform::open_uri(AKHSIA_WEBSITE_URL) {
        let template = trc(
            "about.error.open_website",
            "Unable to open website: {error}",
        );
        show_about_error(parent, &template.replace("{error}", &error));
    }
}

/// Opens the user manual in the desktop's default web browser. Shows an error over `parent` if it can't.
pub(crate) fn open_manual(parent: &gtk::Window) {
    if let Err(error) = crate::platform::open_uri(MANUAL_URL) {
        let template = trc("help.error.open_manual", "Unable to open the manual: {error}");
        AkhErrorDialog::new(&template.replace("{error}", &error))
            .with_title(trc("help.manual.title", "Manual"))
            .with_subtitle(trc("help.error.subtitle", "The manual could not be opened"))
            .with_button_label(trc("about.error.close", "Close"))
            .show_modal(parent);
    }
}

/// Builds the License child page.
fn build_license_page() -> gtk::ScrolledWindow {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.add_css_class("about-child-page");
    content.set_margin_top(8);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);

    let license_text = wrapped_label(APP_LICENSE_TEXT);
    license_text.set_focusable(false);
    content.append(&license_text);

    scrolled_page(&content)
}

/// Builds the Credits child page from the bundled cargo-about data.
fn build_credits_page() -> gtk::ScrolledWindow {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.add_css_class("about-child-page");
    content.set_margin_top(8);
    content.set_margin_bottom(18);
    content.set_margin_start(12);
    content.set_margin_end(12);

    let credits = load_credits();
    let open_expander = Rc::new(RefCell::new(None::<gtk::Expander>));
    for credit in credits {
        content.append(&build_credit_card(credit, open_expander.clone()));
    }

    scrolled_page(&content)
}

/// Builds the Assets child page: the bundled fonts, from metadata generated at build time, the icons and data.
fn build_assets_page() -> gtk::ScrolledWindow {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 8);
    content.add_css_class("about-child-page");
    content.set_margin_top(8);
    content.set_margin_bottom(18);
    content.set_margin_start(12);
    content.set_margin_end(12);

    let mut assets = load_font_credits();
    assets.extend(load_asset_credits());
    let open_expander = Rc::new(RefCell::new(None::<gtk::Expander>));
    for asset in assets {
        content.append(&build_font_card(asset, open_expander.clone()));
    }

    if content.first_child().is_none() {
        let label = wrapped_label("No bundled font assets were generated for this build.");
        content.append(&label);
    }

    scrolled_page(&content)
}

/// Builds one expandable third-party library credit card.
fn build_credit_card(
    credit: LibraryCredit,
    open_expander: Rc<RefCell<Option<gtk::Expander>>>,
) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("about-card");
    card.add_css_class("about-credit-card");
    card.set_hexpand(true);

    let expander = gtk::Expander::new(None);
    expander.add_css_class("about-credit-expander");
    expander.set_hexpand(true);

    let header = gtk::Box::new(gtk::Orientation::Vertical, 3);
    let name = gtk::Label::new(Some(&credit.name));
    name.set_xalign(0.0);
    name.add_css_class("heading");
    header.append(&name);
    let version_template = trc("about.credits.version", "Version {version}");
    let version = gtk::Label::new(Some(
        &version_template.replace("{version}", &credit.version),
    ));
    version.set_xalign(0.0);
    version.add_css_class("dim-label");
    header.append(&version);
    let license_template = trc(
        "about.credits.license_terms",
        "Used under the terms of {license}",
    );
    let license = gtk::Label::new(Some(
        &license_template.replace("{license}", &credit.license),
    ));
    license.set_xalign(0.0);
    license.set_wrap(true);
    header.append(&license);
    expander.set_label_widget(Some(&header));

    let details = gtk::Box::new(gtk::Orientation::Vertical, 10);
    details.set_margin_top(10);
    for license_text in credit.license_texts {
        let title = gtk::Label::new(Some(&license_text.name));
        title.set_xalign(0.0);
        title.add_css_class("heading");
        details.append(&title);
        let text = gtk::Label::new(Some(&license_text.text));
        text.set_xalign(0.0);
        text.set_wrap(true);
        text.set_selectable(true);
        details.append(&text);
    }
    expander.set_child(Some(&details));

    let expander_for_signal = expander.clone();
    expander.connect_expanded_notify(move |expander| {
        if !expander.is_expanded() {
            return;
        }
        if let Some(previous) = open_expander
            .borrow_mut()
            .replace(expander_for_signal.clone())
            && previous != expander_for_signal
        {
            previous.set_expanded(false);
        }
    });
    card.append(&expander);
    card
}

/// Builds one expandable bundled-font credit card.
fn build_font_card(
    font: FontCredit,
    open_expander: Rc<RefCell<Option<gtk::Expander>>>,
) -> gtk::Box {
    let card = gtk::Box::new(gtk::Orientation::Vertical, 0);
    card.add_css_class("about-card");
    card.add_css_class("about-credit-card");
    card.set_hexpand(true);

    let expander = gtk::Expander::new(None);
    expander.add_css_class("about-credit-expander");
    expander.set_hexpand(true);

    let header = gtk::Box::new(gtk::Orientation::Vertical, 3);
    let name = gtk::Label::new(Some(&font.name));
    name.set_xalign(0.0);
    name.add_css_class("heading");
    header.append(&name);

    let files = gtk::Label::new(Some(&font.files.join(", ")));
    files.set_xalign(0.0);
    files.set_wrap(false);
    files.set_single_line_mode(true);
    files.set_ellipsize(gtk::pango::EllipsizeMode::End);
    files.add_css_class("dim-label");
    header.append(&files);

    expander.set_label_widget(Some(&header));

    let details = gtk::Box::new(gtk::Orientation::Vertical, 10);
    details.set_margin_top(10);
    let full_files = gtk::Label::new(Some(&font.files.join(", ")));
    full_files.set_xalign(0.0);
    full_files.set_wrap(true);
    full_files.add_css_class("dim-label");
    details.append(&full_files);

    details.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    for (index, license_text) in font.license_texts.into_iter().enumerate() {
        if index > 0 {
            details.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        }
        let text = gtk::Label::new(Some(&license_text.text));
        text.set_xalign(0.0);
        text.set_wrap(true);
        text.set_selectable(true);
        details.append(&text);
    }
    expander.set_child(Some(&details));

    let expander_for_signal = expander.clone();
    expander.connect_expanded_notify(move |expander| {
        if !expander.is_expanded() {
            return;
        }
        if let Some(previous) = open_expander
            .borrow_mut()
            .replace(expander_for_signal.clone())
            && previous != expander_for_signal
        {
            previous.set_expanded(false);
        }
    });
    card.append(&expander);
    card
}

/// Parses bundled credit data, falling back to an explanatory placeholder.
fn load_credits() -> Vec<LibraryCredit> {
    serde_json::from_str(CREDITS_JSON).unwrap_or_else(|_| {
        vec![LibraryCredit {
            name: String::from("Credits data unavailable"),
            version: String::from(env!("CARGO_PKG_VERSION")),
            license: String::from("Unknown"),
            license_texts: vec![CreditLicenseText {
                name: String::from("Credits"),
                text: String::from(
                    "The bundled third-party credits file could not be parsed. Regenerate it with cargo-about.",
                ),
            }],
        }]
    })
}

/// Converts build-time bundled font data into owned About-window values.
fn load_font_credits() -> Vec<FontCredit> {
    BUNDLED_FONT_CREDITS
        .iter()
        .map(|font| FontCredit {
            name: format!("Font {}", font.name),
            files: font.files.iter().map(|file| file.to_string()).collect(),
            license_texts: vec![CreditLicenseText {
                name: font.license_name.to_string(),
                text: font.license_text.to_string(),
            }],
        })
        .collect()
}

fn load_asset_credits() -> Vec<FontCredit> {
    ASSET_CREDITS
        .iter()
        .map(|asset| FontCredit {
            name: asset.name.to_string(),
            files: vec![asset.file.to_string()],
            license_texts: vec![CreditLicenseText {
                name: String::from("LICENSE"),
                text: format!("{}\n\n{}", asset.source, asset.license_text),
            }],
        })
        .collect()
}

/// Wraps a box in a scrolled page container.
fn scrolled_page(content: &gtk::Box) -> gtk::ScrolledWindow {
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_child(Some(content));
    scroller
}

/// Builds one selectable wrapped body label.
fn wrapped_label(text: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(text));
    label.set_xalign(0.0);
    label.set_wrap(true);
    label.set_selectable(true);
    label
}

/// Shows a small error dialog for About-window actions.
fn show_about_error(parent: &gtk::Window, message: &str) {
    AkhErrorDialog::new(message)
        .with_title(trc("about.window.title", "About Akhsia"))
        .with_subtitle(trc("about.error.subtitle", "About window error"))
        .with_button_label(trc("about.error.close", "Close"))
        .show_modal(parent);
}

/// Installs Escape handling for the About window.
fn install_about_escape_handler(window: &gtk::Window) {
    let key_controller = gtk::EventControllerKey::new();
    {
        let window = window.clone();
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                window.close();
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    window.add_controller(key_controller);
}

/// Installs About-window card and page styles.
fn install_about_css() {
    let Some(display) = gtk::gdk::Display::default() else {
        return;
    };
    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "
        .about-page {
            background: @theme_bg_color;
        }
        .about-version-pill {
            border-radius: 999px;
            padding: 4px 14px;
            font-weight: 700;
        }
        .about-version-stable {
            background: #9fe7dc;
            color: #111111;
        }
        .about-version-beta {
            background: #d64a7f;
            color: #ffffff;
        }
        .about-version-alpha {
            background: #4f555c;
            color: #ffffff;
        }
        .about-card {
            border-radius: 8px;
            padding: 12px;
            background: @theme_base_color;
            box-shadow: 0 1px 3px alpha(black, 0.18);
        }
        .about-credit-card {
            padding: 10px 12px;
        }
        expander.about-credit-expander {
            background: transparent;
            padding: 0;
        }
        .about-child-header {
            border-bottom: 1px solid alpha(@theme_fg_color, 0.12);
        }
        ",
    );
    gtk::style_context_add_provider_for_display(
        &display,
        &provider,
        gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
    );
}
