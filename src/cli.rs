//! Command-line parsing and headless recognition; no window or renderer required.
mod progress;

pub use progress::ProgressMode;
use std::{ffi::OsString, io::Write, path::PathBuf};

use crate::{
    document_import::open_document,
    input::{self, InputKind},
    musicxml, recognition,
};

pub const HELP: &str = "libreOMR

Usage: libreomr [FILE] [--cli [--out FILE] [--silent]]

  FILE          Open a saved JSON project or a PDF/PNG/JPEG/TIFF/BMP sheet
  --cli         Recognize/export without opening the UI; requires FILE
  --out FILE    Complete output file path (including filename); requires --cli
                Default: replace the input extension with .musicxml
  --silent      Suppress all progress and notices; requires --cli
                Errors still go to stderr
  --help, -h    Show this help

Options may appear before or after FILE. Use -- before a filename starting with -.
Saved projects are exported with their corrections, without recognizing again.
Exit codes: 0 success, 1 loading/recognition/export error, 2 invalid arguments.
";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub input: Option<PathBuf>,
    pub cli: bool,
    pub output: Option<PathBuf>,
    pub silent: bool,
    pub help: bool,
}

pub fn parse(args: impl IntoIterator<Item = OsString>) -> Result<Options, String> {
    let mut options = Options::default();
    let mut args = args.into_iter();
    let mut positional = false;
    while let Some(arg) = args.next() {
        if !positional {
            match arg.to_str() {
                Some("--") => {
                    positional = true;
                    continue;
                }
                Some("--help" | "-h") => {
                    options.help = true;
                    continue;
                }
                Some("--cli") => {
                    options.cli = true;
                    continue;
                }
                Some("--silent") => {
                    options.silent = true;
                    continue;
                }
                Some("--out") => {
                    if options.output.is_some() {
                        return Err("--out may only be specified once".into());
                    }
                    let value = args
                        .next()
                        .filter(|value| {
                            !value.is_empty() && !value.to_string_lossy().starts_with("--")
                        })
                        .ok_or("--out requires an output file path")?;
                    options.output = Some(value.into());
                    continue;
                }
                _ if arg.to_string_lossy().starts_with('-') => {
                    return Err(format!("Unknown option: {}", arg.to_string_lossy()));
                }
                _ => {}
            }
        }
        if arg.is_empty() {
            return Err("Input file path must not be empty".into());
        }
        if options.input.replace(arg.into()).is_some() {
            return Err("Only one input file is supported".into());
        }
    }
    if !options.help {
        if options.cli && options.input.is_none() {
            return Err("--cli requires an input file".into());
        }
        if !options.cli && (options.output.is_some() || options.silent) {
            return Err("--out and --silent require --cli".into());
        }
    }
    Ok(options)
}

pub fn run(
    options: &Options,
    output_stream: &mut impl Write,
    mode: ProgressMode,
) -> Result<(), String> {
    let input = options
        .input
        .as_deref()
        .ok_or("--cli requires an input file")?;
    let output = options
        .output
        .clone()
        .unwrap_or_else(|| input.with_extension("musicxml"));
    // Export atomically, and never replace the source even with an explicit --out.
    let source = input
        .canonicalize()
        .map_err(|error| format!("{}: {error}", input.display()))?;
    if output.canonicalize().is_ok_and(|path| path == source) {
        return Err("Output file must differ from the input file".into());
    }
    let mut report = progress::Reporter::new(output_stream, options.silent, mode);
    let scores = match input::detect(input)? {
        InputKind::Project => {
            report.update("Loading saved recognition project");
            input::read_project(input)?
                .into_iter()
                .map(|page| page.score)
                .collect::<Vec<_>>()
        }
        InputKind::Sheet => {
            report.update("Discovering document pages");
            let pages = open_document(input)?;
            let mut scores = Vec::with_capacity(pages.len());
            for (index, page) in pages.iter().enumerate() {
                let prefix = format!("Page {}/{}", index + 1, pages.len());
                report.update(&format!("{prefix}: loading {}", page.name()));
                let image = page.render()?;
                let text = page.text();
                let image = if text.is_empty() {
                    report.update(&format!("{prefix}: checking skew"));
                    recognition::straighten(image)
                } else {
                    image
                };
                scores.push(
                    recognition::recognize_with_options(
                        &image,
                        text,
                        recognition::RecognitionOptions::default(),
                        |step| {
                            report.update(&format!(
                                "{prefix}: {}% {}",
                                (step.fraction() * 100.0) as u32,
                                crate::i18n::tr(step.stage)
                            ));
                        },
                    )
                    .map_err(|error| format!("{}: {error}", page.name()))?,
                );
            }
            scores
        }
    };
    let title = input
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("score");
    report.update("Exporting MusicXML");
    let scores: Vec<_> = scores.iter().collect();
    let warnings = musicxml::write_pages(&scores, title, &output)
        .map_err(|error| format!("{}: {error}", output.display()))?;
    report.finish(
        &format!("MusicXML exported: {}", output.display()),
        &warnings,
    );
    Ok(())
}
