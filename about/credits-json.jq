# Converts `cargo about generate --format json` output into the compact model
# consumed by `src/ui/about_window.rs`.
[
  . as $root
  | .crates[] as $crate
  | select($crate.package.name != "akhsia")
  | {
      name: $crate.package.name,
      version: $crate.package.version,
      license: ($crate.license // $crate.package.license // "Unknown"),
      license_texts: [
        $root.licenses[]
        | select(any(.used_by[]?; (
            .crate.name == $crate.package.name
            and .crate.version == $crate.package.version
          )))
        | {
            name: .name,
            text: .text
          }
      ]
    }
]
| sort_by(.name, .version)
