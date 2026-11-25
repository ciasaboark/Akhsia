//! `akhsia-thumbnailer`: makes the thumbnail of an Akhsia report file for a file manager.
//!
//! It follows the Freedesktop thumbnail specification: the file manager runs it as
//! `akhsia-thumbnailer -s SIZE INPUT OUTPUT`, with the names from the `Exec` line of a `.thumbnailer` file, and keeps
//! the PNG that is written. The program does not need a window, a display or the rest of Akhsia. It exits with 0
//! when it wrote a thumbnail, 1 when it could not make one (a damaged file, or a report saved without a preview), and
//! 2 when it was started wrongly.
#![allow(dead_code)]

use std::ffi::OsString;
use std::path::PathBuf;
use std::process::ExitCode;

#[path = "../akh_wrapper/mod.rs"]
mod akh_wrapper;
#[path = "../thumbnail.rs"]
mod thumbnail;

/// The part of the program that reports problems to the developers. This program never does, and the file reader
/// that it shares with Akhsia calls it.
mod crash_reporting {
    pub(crate) fn report(_label: &'static str, _category: &str) {}
}

/// The thumbnail size that is made when none is asked for, in pixels.
const DEFAULT_SIZE: u32 = 128;

/// What the program was asked to do.
#[derive(Debug, PartialEq, Eq)]
struct Request {
    size: u32,
    input: PathBuf,
    output: PathBuf,
}

/// Reads the command line: `-s SIZE` or `--size SIZE` (also `-sSIZE` and `--size=SIZE`), the input and the output.
/// The input may be given as a `file://` address.
fn parse_args(args: impl IntoIterator<Item = OsString>) -> Result<Request, String> {
    let mut size = DEFAULT_SIZE;
    let mut names: Vec<OsString> = Vec::new();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        let value = if text == "-s" || text == "--size" {
            Some(args.next().ok_or_else(|| format!("{text} needs a size"))?.to_string_lossy().into_owned())
        } else if let Some(value) = text.strip_prefix("--size=") {
            Some(value.to_string())
        } else if let Some(value) = text.strip_prefix("-s").filter(|value| !value.is_empty() && value.chars().all(|c| c.is_ascii_digit())) {
            Some(value.to_string())
        } else {
            None
        };
        match value {
            Some(value) => {
                size = value.parse::<u32>().ok().filter(|size| *size > 0).ok_or_else(|| format!("{value} is not a size"))?;
            }
            None => names.push(arg),
        }
    }
    let [input, output] = <[OsString; 2]>::try_from(names).map_err(|names| format!("expected an input and an output, got {} names", names.len()))?;
    Ok(Request { size, input: input_path(&input), output: PathBuf::from(output) })
}

/// The path of the input, whether it was given as a path or as a `file://` address.
fn input_path(input: &OsString) -> PathBuf {
    let text = input.to_string_lossy();
    match text.strip_prefix("file://") {
        Some(rest) => {
            // The host, if there is one, is dropped, and the escapes are undone.
            let path = rest.find('/').map_or("", |slash| &rest[slash..]);
            PathBuf::from(percent_decode(path))
        }
        None => PathBuf::from(input),
    }
}

/// Undoes the `%XX` escapes of an address.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| bytes.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn main() -> ExitCode {
    let request = match parse_args(std::env::args_os().skip(1)) {
        Ok(request) => request,
        Err(message) => {
            eprintln!("akhsia-thumbnailer: {message}");
            eprintln!("usage: akhsia-thumbnailer [-s SIZE] INPUT OUTPUT");
            return ExitCode::from(2);
        }
    };
    let made = match thumbnail::thumbnail_png(&request.input, request.size) {
        Ok(made) => made,
        Err(error) => {
            eprintln!("akhsia-thumbnailer: {}: {error}", request.input.display());
            return ExitCode::from(1);
        }
    };
    if let Err(error) = std::fs::write(&request.output, made) {
        eprintln!("akhsia-thumbnailer: cannot write {}: {error}", request.output.display());
        return ExitCode::from(1);
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Request, String> {
        parse_args(args.iter().map(OsString::from))
    }

    #[test]
    fn the_command_line_of_a_thumbnailer_entry_is_understood() {
        let expected = Request { size: 256, input: "/home/a/report.akh".into(), output: "/tmp/out.png".into() };
        assert_eq!(parse(&["-s", "256", "/home/a/report.akh", "/tmp/out.png"]), Ok(expected));
        for form in [["-s256", "/home/a/report.akh", "/tmp/out.png"], ["--size=256", "/home/a/report.akh", "/tmp/out.png"]] {
            assert_eq!(parse(&form).unwrap().size, 256);
        }
        assert_eq!(parse(&["--size", "64", "a.akh", "b.png"]).unwrap().size, 64);
        assert_eq!(parse(&["a.akh", "b.png"]).unwrap().size, DEFAULT_SIZE);
        assert_eq!(parse(&["a.akh", "b.png", "-s", "32"]).unwrap().size, 32, "the size may come last");
    }

    #[test]
    fn a_wrong_command_line_is_refused() {
        for args in [&[][..], &["a.akh"], &["a.akh", "b.png", "c"], &["-s"], &["-s", "big", "a.akh", "b.png"], &["-s", "0", "a.akh", "b.png"], &["-s", "-4", "a.akh", "b.png"]] {
            assert!(parse(args).is_err(), "{args:?}");
        }
    }

    #[test]
    fn an_address_is_turned_into_a_path() {
        assert_eq!(parse(&["file:///home/a/My%20Report.akh", "o.png"]).unwrap().input, PathBuf::from("/home/a/My Report.akh"));
        assert_eq!(parse(&["file://localhost/home/a/r.akh", "o.png"]).unwrap().input, PathBuf::from("/home/a/r.akh"));
        assert_eq!(parse(&["/home/a/100%.akh", "o.png"]).unwrap().input, PathBuf::from("/home/a/100%.akh"), "a path is left as it is");
        assert_eq!(percent_decode("a%2"), "a%2");
        assert_eq!(percent_decode("%zz%41"), "%zzA");
    }
}
