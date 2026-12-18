# The Linux x64 build environment: everything scripts/build-linux-appimage-x64.sh needs.
#
# Debian 13 is the oldest release with libadwaita 1.7, which Akhsia requires (the v1_7 feature in Cargo.toml). The
# AppImage bundles GTK and libadwaita from here but uses the host's glibc, so this base also sets the oldest
# distribution the AppImage runs on.
#
# Tool versions are pinned so that a build does not change because a tool did. Raise them here, on purpose.
FROM debian:trixie

ARG RUST_VERSION=1.95.0
ARG BLUEPRINT_VERSION=0.19.0
ARG CARGO_ABOUT_VERSION=0.9.0
ARG CARGO_PACKAGER_VERSION=0.11.8

ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential pkg-config clang libclang-dev curl ca-certificates git file xz-utils \
        libgtk-4-dev libadwaita-1-dev libgtksourceview-5-dev libglib2.0-dev-bin \
        gettext unixodbc-dev librsvg2-common \
        python3 python3-gi meson ninja-build gir1.2-gtk-4.0 gir1.2-adw-1 \
    && rm -rf /var/lib/apt/lists/*

# blueprint-compiler compiles the .blp interface files at build time. Debian's is older than the one the .blp files
# are written for, so it is installed from the project's own tag with Meson, as the project documents. At run time it
# needs only PyGObject, which Debian provides.
RUN git clone --depth 1 --branch "${BLUEPRINT_VERSION}" https://gitlab.gnome.org/GNOME/blueprint-compiler.git /tmp/blueprint \
    && meson setup /tmp/blueprint/build /tmp/blueprint --prefix=/usr/local \
    && meson install -C /tmp/blueprint/build \
    && rm -rf /tmp/blueprint \
    && blueprint-compiler --version

# Rust and the two Cargo tools live outside any home folder, readable by whichever user the build runs as. The build
# gives Cargo its own CARGO_HOME for downloads.
ENV RUSTUP_HOME=/opt/rustup CARGO_HOME=/opt/cargo PATH=/opt/cargo/bin:$PATH
RUN curl -fsSL https://sh.rustup.rs | sh -s -- -y --no-modify-path --profile minimal --default-toolchain "${RUST_VERSION}" \
    && cargo install --locked cargo-about --version "${CARGO_ABOUT_VERSION}" --features cli \
    && cargo install --locked cargo-packager --version "${CARGO_PACKAGER_VERSION}" \
    && rm -rf /opt/cargo/registry /opt/cargo/git \
    && chmod -R a+rX /opt/rustup /opt/cargo

# linuxdeploy and appimagetool are AppImages themselves. A container has no FUSE, so they unpack and run instead.
ENV APPIMAGE_EXTRACT_AND_RUN=1
