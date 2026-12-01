#![cfg(feature = "desktop")]

use std::{
    ffi::OsString,
    io::{Cursor, Read},
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
    time::{Duration as Timeout, Instant},
};

use image::{DynamicImage, GrayImage, ImageFormat, Luma};
use libreomr::{
    cli, input,
    model::{Clef, Duration, Project, ProjectDocument, ProjectPage, Score, Staff, StaffHeader},
    musicxml, recognition,
};

fn parse(args: &[&str]) -> Result<cli::Options, String> {
    cli::parse(args.iter().map(OsString::from))
}

fn execute(args: &[&std::ffi::OsStr]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_libreomr"));
    command
        .args(args)
        // Opening a renderer would fail even on a machine with a working GPU.
        .env("WGPU_BACKEND", "");
    capture(command)
}

fn capture(mut command: Command) -> Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // Drain both pipes while the process runs; verbose multipage output can
    // exceed the pipe buffer even when recognition completes successfully.
    let collect = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).unwrap();
            bytes
        })
    };
    let stdout = collect(Box::new(child.stdout.take().unwrap()));
    let stderr = collect(Box::new(child.stderr.take().unwrap()));
    let deadline = Instant::now() + Timeout::from_secs(90);
    while child.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!(
                "CLI did not exit: {}",
                String::from_utf8_lossy(&stderr.join().unwrap())
            );
        }
        std::thread::sleep(Timeout::from_millis(20));
    }
    Output {
        status: child.wait().unwrap(),
        stdout: stdout.join().unwrap(),
        stderr: stderr.join().unwrap(),
    }
}

#[cfg(target_os = "windows")]
#[test]
fn powershell_waits_without_a_pipeline_and_receives_the_actual_exit_code() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("Noten ä.json");
    project(&source);
    let target = source.with_extension("musicxml");
    let mut command = Command::new("powershell.exe");
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", r#"
$global:LASTEXITCODE = 73
& $env:LIBREOMR_TEST_BINARY $env:LIBREOMR_TEST_INPUT --cli --silent
$code = $LASTEXITCODE
if ($code -ne 0) { throw "Expected export exit code 0, got $code" }
if (-not (Test-Path -LiteralPath $env:LIBREOMR_TEST_OUTPUT)) { throw 'Export was not finished before the next command' }
Write-Output "completed:$code"
& $env:LIBREOMR_TEST_BINARY --cli --silent
if ($LASTEXITCODE -ne 2) { throw "Expected argument error exit code 2, got $LASTEXITCODE" }
exit 0
"#])
        .env("LIBREOMR_TEST_BINARY", env!("CARGO_BIN_EXE_libreomr"))
        .env("LIBREOMR_TEST_INPUT", &source)
        .env("LIBREOMR_TEST_OUTPUT", &target)
        .env("WGPU_BACKEND", "");
    let output = capture(command);
    assert!(output.status.success(), "{output:?}");
    assert_eq!(
        String::from_utf8_lossy(&output.stdout).trim(),
        "completed:0"
    );
    assert!(target.is_file());
    assert!(String::from_utf8_lossy(&output.stderr).contains("--cli requires an input file"));
}

fn score(pitch: f32) -> Score {
    let mut score = Score {
        staves: vec![Staff {
            lines: [40.0, 50.0, 60.0, 70.0, 80.0],
            left: 10.0,
            right: 500.0,
            header: StaffHeader {
                clef: Clef::Treble,
                ..Default::default()
            },
        }],
        ..Default::default()
    };
    score.add_note(100.0, pitch).unwrap();
    score.notes[0].duration = Duration::Whole;
    score.notes[0].confirmed = true;
    score
}

fn png() -> Vec<u8> {
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageLuma8(GrayImage::from_pixel(32, 32, Luma([255])))
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    png.into_inner()
}

fn project(path: &Path) -> Vec<Score> {
    let scores = vec![score(55.0), score(70.0)];
    let document = ProjectDocument {
        version: 2,
        pages: scores
            .iter()
            .enumerate()
            .map(|(index, score)| ProjectPage {
                image_name: format!("page-{index}.png"),
                image_png: png(),
                score: score.clone(),
            })
            .collect(),
    };
    std::fs::write(path, serde_json::to_vec(&document).unwrap()).unwrap();
    scores
}

#[test]
fn arguments_allow_ordering_spaces_unicode_and_option_terminator() {
    assert_eq!(parse(&[]).unwrap(), cli::Options::default());
    assert_eq!(
        parse(&["sheet.pdf"]).unwrap().input,
        Some(PathBuf::from("sheet.pdf"))
    );
    let first = parse(&[
        "Noten ä.pdf",
        "--cli",
        "--out",
        "Ziel ä.musicxml",
        "--silent",
    ])
    .unwrap();
    let second = parse(&[
        "--silent",
        "--out",
        "Ziel ä.musicxml",
        "--cli",
        "Noten ä.pdf",
    ])
    .unwrap();
    assert_eq!(first, second);
    assert!(first.cli && first.silent);
    assert_eq!(first.output, Some(PathBuf::from("Ziel ä.musicxml")));
    assert_eq!(
        parse(&["--cli", "--", "--score.pdf"]).unwrap().input,
        Some(PathBuf::from("--score.pdf"))
    );
    for args in [
        vec!["--cli"],
        vec!["--out"],
        vec!["--silent"],
        vec!["--unknown"],
        vec!["--cli", "a.pdf", "--out", "--silent"],
        vec!["a.pdf", "b.pdf"],
        vec!["--cli", "a.pdf", "--out", "a.xml", "--out", "b.xml"],
        vec![""],
    ] {
        assert!(parse(&args).is_err(), "{args:?}");
    }
}

#[test]
fn help_and_failures_return_codes_and_stderr_without_opening_windows() {
    let help = execute(&["--help".as_ref()]);
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("--silent"));
    assert!(help.stderr.is_empty());
    for arg in ["--cli", "--unknown", "--silent"] {
        let output = execute(&[arg.as_ref()]);
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
    let directory = tempfile::tempdir().unwrap();
    let missing = directory.path().join("missing.pdf");
    let output = execute(&["--cli".as_ref(), missing.as_os_str(), "--silent".as_ref()]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty());
    assert!(!output.stderr.is_empty());
    assert!(!missing.with_extension("musicxml").exists());
}

#[test]
fn silent_project_export_preserves_corrections_and_all_pages() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("Noten ä.libreomr.json");
    let scores = project(&source);
    let before = std::fs::read(&source).unwrap();
    let output = execute(&[source.as_os_str(), "--cli".as_ref(), "--silent".as_ref()]);
    assert!(output.status.success(), "{:?}", output);
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    let expected =
        musicxml::export_pages(&scores.iter().collect::<Vec<_>>(), "Noten ä.libreomr").unwrap();
    assert_eq!(
        std::fs::read_to_string(source.with_extension("musicxml")).unwrap(),
        expected.xml
    );
    assert_eq!(std::fs::read(&source).unwrap(), before);

    let target = directory.path().join("custom output.xml");
    std::fs::write(&target, "previous output").unwrap();
    let output = execute(&[
        "--out".as_ref(),
        target.as_os_str(),
        "--cli".as_ref(),
        source.as_os_str(),
    ]);
    assert!(output.status.success(), "{:?}", output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("MusicXML exported:"));
    assert_eq!(std::fs::read_to_string(target).unwrap(), expected.xml);
}

#[test]
fn live_export_updates_one_line_and_clears_it_before_returning_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("score.json");
    project(&source);
    let options = cli::Options {
        input: Some(source.clone()),
        cli: true,
        ..Default::default()
    };
    let mut output = Vec::new();
    cli::run(&options, &mut output, cli::ProgressMode::Terminal).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(source.with_extension("musicxml").is_file());
    assert_eq!(output.matches('\n').count(), 1, "{output:?}");
    assert!(output.contains('\r'));
    assert!(!output.contains("Notice:"));
    assert!(
        output
            .lines()
            .last()
            .unwrap()
            .contains("MusicXML exported:")
    );

    std::fs::write(&source, br#"{"version":99,"pages":[]}"#).unwrap();
    let mut output = Vec::new();
    assert!(cli::run(&options, &mut output, cli::ProgressMode::Terminal).is_err());
    let output = String::from_utf8(output).unwrap();
    assert!(!output.contains('\n'));
    assert!(output.rsplit('\r').nth(1).unwrap().trim().is_empty());
}

#[test]
fn legacy_project_is_detected_by_content_and_not_recognized_again() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("recognition.data");
    let legacy = Project {
        version: 1,
        image_name: "original.png".into(),
        image_png: png(),
        score: score(50.0),
    };
    std::fs::write(&source, serde_json::to_vec(&legacy).unwrap()).unwrap();
    assert_eq!(input::detect(&source).unwrap(), input::InputKind::Project);
    let output = execute(&["--cli".as_ref(), source.as_os_str(), "--silent".as_ref()]);
    assert!(output.status.success(), "{:?}", output);
    assert_eq!(
        std::fs::read_to_string(source.with_extension("musicxml")).unwrap(),
        musicxml::export_pages(&[&legacy.score], "recognition")
            .unwrap()
            .xml
    );
}

#[test]
fn failed_export_keeps_existing_files_and_reports_errors_in_silent_mode() {
    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("score.json");
    project(&source);
    let original = std::fs::read(&source).unwrap();
    let same = execute(&[
        "--cli".as_ref(),
        source.as_os_str(),
        "--out".as_ref(),
        source.as_os_str(),
        "--silent".as_ref(),
    ]);
    assert_eq!(same.status.code(), Some(1));
    assert!(same.stdout.is_empty() && !same.stderr.is_empty());
    assert_eq!(std::fs::read(&source).unwrap(), original);

    let target = directory.path().join("output.musicxml");
    for bad in [br#"{"version":99,"pages":[]}"#.as_slice(), b"invalid JSON"] {
        std::fs::write(&source, bad).unwrap();
        std::fs::write(&target, "keep existing export").unwrap();
        let output = execute(&[
            "--cli".as_ref(),
            source.as_os_str(),
            "--out".as_ref(),
            target.as_os_str(),
            "--silent".as_ref(),
        ]);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty() && !output.stderr.is_empty());
        assert_eq!(
            std::fs::read_to_string(&target).unwrap(),
            "keep existing export"
        );
    }
    project(&source);
    let unavailable = directory.path().join("missing").join("output.musicxml");
    let output = execute(&[
        "--cli".as_ref(),
        source.as_os_str(),
        "--out".as_ref(),
        unavailable.as_os_str(),
        "--silent".as_ref(),
    ]);
    assert_eq!(output.status.code(), Some(1));
    assert!(output.stdout.is_empty() && !output.stderr.is_empty());
}

#[test]
fn sheets_are_recognized_headlessly_including_multipage_tiff() {
    let directory = tempfile::tempdir().unwrap();
    let image = recognition::demo_image();
    let source = directory.path().join("sheet.png");
    image.save(&source).unwrap();
    assert_eq!(input::detect(&source).unwrap(), input::InputKind::Sheet);
    let output = execute(&["--cli".as_ref(), source.as_os_str(), "--silent".as_ref()]);
    assert!(output.status.success(), "{:?}", output);
    assert!(output.stdout.is_empty() && output.stderr.is_empty());
    let xml = std::fs::read_to_string(source.with_extension("musicxml")).unwrap();
    assert!(xml.contains("<note>") && xml.contains("<score-partwise"));

    let source = directory.path().join("two-pages.tiff");
    let mut bytes = Cursor::new(Vec::new());
    {
        let mut encoder = tiff::encoder::TiffEncoder::new(&mut bytes).unwrap();
        for _ in 0..2 {
            encoder
                .write_image::<tiff::encoder::colortype::Gray8>(
                    image.width(),
                    image.height(),
                    image.as_raw(),
                )
                .unwrap();
        }
    }
    std::fs::write(&source, bytes.into_inner()).unwrap();
    let output = execute(&[source.as_os_str(), "--cli".as_ref()]);
    assert!(output.status.success(), "{:?}", output);
    assert!(String::from_utf8_lossy(&output.stdout).contains("Page 2/2: 100%"));
    let combined = std::fs::read_to_string(source.with_extension("musicxml")).unwrap();
    assert_eq!(
        combined.matches("<note>").count(),
        xml.matches("<note>").count() * 2
    );
}
