//! Validates a staged Windows x64 runtime without loading or executing its DLLs.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Reads a little-endian field with bounds checks so malformed runtime files
/// produce a packaging error rather than a panic.
fn integer(bytes: &[u8], offset: usize, width: usize) -> Result<u32, String> {
    let field = bytes
        .get(offset..offset + width)
        .ok_or("Truncated PE header")?;
    Ok(field.iter().enumerate().fold(0, |value, (index, byte)| {
        value | (u32::from(*byte) << (index * 8))
    }))
}

/// Extracts ordinary and delayed imports, rejecting unsupported architectures.
fn imports(bytes: &[u8]) -> Result<Vec<String>, String> {
    if bytes.get(..2) != Some(b"MZ") {
        return Err("Missing DOS signature".into());
    }
    let pe = integer(bytes, 0x3c, 4)? as usize;
    if bytes.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("Missing PE signature".into());
    }
    if integer(bytes, pe + 4, 2)? != 0x8664 {
        return Err("Runtime must contain x64 PE binaries".into());
    }
    let optional = pe + 24;
    if integer(bytes, optional, 2)? != 0x20b {
        return Err("Runtime must use PE32+ headers".into());
    }
    let sections = optional + integer(bytes, pe + 20, 2)? as usize;
    let count = integer(bytes, pe + 6, 2)? as usize;
    let section_bytes = count.checked_mul(40).ok_or("Too many PE sections")?;
    if bytes.get(sections..sections + section_bytes).is_none() {
        return Err("Truncated PE sections".into());
    }
    let rva_offset = |rva: u32| -> Result<usize, String> {
        for index in 0..count {
            let section = sections + index * 40;
            let start = integer(bytes, section + 12, 4)?;
            let size = integer(bytes, section + 16, 4)?;
            if rva >= start && rva - start < size {
                return Ok((integer(bytes, section + 20, 4)? as usize) + (rva - start) as usize);
            }
        }
        Err("PE import points outside file sections".into())
    };
    let mut result = Vec::new();
    let directories = integer(bytes, optional + 108, 4)?;
    for (index, stride, name_offset) in [(1, 20, 12), (13, 32, 4)] {
        if directories <= index {
            continue;
        }
        let rva = integer(bytes, optional + 112 + index as usize * 8, 4)?;
        if rva == 0 {
            continue;
        }
        let mut descriptor = rva_offset(rva)?;
        loop {
            let entry = bytes
                .get(descriptor..descriptor + stride)
                .ok_or("Truncated PE imports")?;
            if entry.iter().all(|byte| *byte == 0) {
                break;
            }
            // PE32+ delayed imports must use RVA-based descriptors.
            if index == 13 && integer(bytes, descriptor, 4)? & 1 == 0 {
                return Err("Unsupported absolute delayed-import descriptor".into());
            }
            let name = rva_offset(integer(bytes, descriptor + name_offset, 4)?)?;
            let tail = bytes.get(name..).ok_or("Invalid PE import name")?;
            let end = tail
                .iter()
                .position(|byte| *byte == 0)
                .ok_or("Unterminated PE import name")?;
            let name = std::str::from_utf8(&tail[..end])
                .map_err(|_| "Non-UTF8 PE import")?
                .to_ascii_lowercase();
            if name.contains(['/', '\\', ':']) {
                return Err("Invalid PE DLL name".into());
            }
            result.push(name);
            descriptor += stride;
        }
    }
    Ok(result)
}

/// Finds all staged executable modules, including dynamically loaded plugins.
fn binaries(directory: &Path, files: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in std::fs::read_dir(directory).map_err(|error| error.to_string())? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            binaries(&path, files)?;
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| {
                extension.eq_ignore_ascii_case("dll") || extension.eq_ignore_ascii_case("exe")
            })
        {
            files.push(path);
        }
    }
    Ok(())
}

/// Validates every staged module's imports against root DLLs and the operating
/// system. Requiring non-system dependencies at the root avoids developer PATH
/// entries masking a broken installer or a plugin's transitive dependencies.
pub(crate) fn validate(stage: &Path, system: &Path) -> Result<(), String> {
    let mut files = Vec::new();
    binaries(stage, &mut files)?;
    let root_names: HashSet<_> = files
        .iter()
        .filter(|path| path.parent() == Some(stage))
        .filter_map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().to_ascii_lowercase())
        })
        .collect();
    let system_names: HashSet<_> = std::fs::read_dir(system)
        .map_err(|error| error.to_string())?
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().to_ascii_lowercase())
        .collect();
    for file in files {
        let bytes = std::fs::read(&file).map_err(|error| error.to_string())?;
        for dependency in imports(&bytes).map_err(|error| format!("{}: {error}", file.display()))? {
            // API-set contracts are resolved by Windows rather than files in
            // System32; ordinary CRT and third-party DLLs must resolve explicitly.
            if dependency.starts_with("api-ms-") || dependency.starts_with("ext-ms-") {
                continue;
            }
            let redistributable = dependency.starts_with("vcruntime")
                || dependency.starts_with("msvcp")
                || dependency.starts_with("concrt");
            if !root_names.contains(&dependency)
                && (redistributable || !system_names.contains(&dependency))
            {
                return Err(format!(
                    "{} requires missing {dependency}. Stage it beside Akhsia.exe.",
                    file.display()
                ));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// Builds a minimal PE32+ image with both import formats so tests exercise
    /// RVA translation and delayed imports without requiring Windows to run.
    fn fixture() -> Vec<u8> {
        let mut bytes = vec![0; 0x600];
        bytes[..2].copy_from_slice(b"MZ");
        for (offset, value) in [
            (0x3c, 0x80u32),
            (0x80, 0x4550),
            (0x84, 0x18664),
            (0x94, 0xf0),
            (0x98, 0x20b),
            (0x104, 16),
            (0x110, 0x1000),
            (0x170, 0x1100),
            (0x194, 0x1000),
            (0x198, 0x400),
            (0x19c, 0x200),
            (0x20c, 0x1040),
            (0x300, 1),
            (0x304, 0x1140),
        ] {
            bytes[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes[0x240..0x24b].copy_from_slice(b"normal.dll\0");
        bytes[0x340..0x34a].copy_from_slice(b"delay.dll\0");
        bytes
    }

    /// Delayed imports are as important as immediate imports: omitting them can
    /// let the program launch and then crash only when a feature is exercised.
    #[test]
    fn imports_include_delayed_dependencies_and_reject_wrong_architecture() {
        let mut bytes = fixture();
        assert_eq!(super::imports(&bytes).unwrap(), ["normal.dll", "delay.dll"]);
        bytes[0x84..0x86].copy_from_slice(&0x14cu16.to_le_bytes());
        assert!(super::imports(&bytes).unwrap_err().contains("x64"));
    }

    /// Developer-installed system DLLs must not conceal omitted third-party
    /// dependencies. Missing nested imports need to stop packaging immediately.
    #[test]
    fn staging_requires_all_non_system_dependencies() {
        let root = std::env::temp_dir().join(format!("akhsia-pe-{}", uuid::Uuid::new_v4()));
        let stage = root.join("stage");
        let system = root.join("system");
        std::fs::create_dir_all(&stage).unwrap();
        std::fs::create_dir_all(&system).unwrap();
        std::fs::write(stage.join("Akhsia.exe"), fixture()).unwrap();
        assert!(
            super::validate(&stage, &system)
                .unwrap_err()
                .contains("normal.dll")
        );
        let mut leaf = fixture();
        leaf[0x110..0x114].fill(0);
        leaf[0x170..0x174].fill(0);
        std::fs::write(stage.join("NORMAL.DLL"), &leaf).unwrap();
        assert!(
            super::validate(&stage, &system)
                .unwrap_err()
                .contains("delay.dll")
        );
        std::fs::write(stage.join("delay.dll"), leaf).unwrap();
        super::validate(&stage, &system).unwrap();
        std::fs::remove_dir_all(root).unwrap();
    }

    /// Corrupt files must produce ordinary errors, not panic while a package is
    /// being assembled. Real PE fixture coverage is provided by the build toolchain.
    #[test]
    fn truncated_binaries_are_rejected() {
        for bytes in [vec![], vec![0; 100], b"MZ".to_vec()] {
            assert!(super::imports(&bytes).is_err());
        }
    }
}
