//! Reproducible per-stage timings and full score snapshots, without a desktop UI.
use libreomr::{document_import, recognition};
use serde_json::json;
use std::{path::PathBuf, time::Instant};

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    if !(2..=5).contains(&args.len()) {
        return Err(
            "Usage: profile_recognition INPUT OUTPUT_DIR [FIRST_PAGE=1] [COUNT=1] [WORKERS=2]"
                .into(),
        );
    }
    let first = args
        .get(2)
        .map_or(Ok(1), |value| value.to_string_lossy().parse::<usize>())
        .map_err(|error| error.to_string())?;
    let count = args
        .get(3)
        .map_or(Ok(1), |value| value.to_string_lossy().parse::<usize>())
        .map_err(|error| error.to_string())?;
    let workers = args
        .get(4)
        .map_or(Ok(2), |value| value.to_string_lossy().parse::<usize>())
        .map_err(|error| error.to_string())?;
    if !matches!(workers, 1 | 2) {
        return Err("WORKERS must be 1 or 2".into());
    }
    let output = PathBuf::from(&args[1]);
    let started = Instant::now();
    let pages = document_import::open_document(&PathBuf::from(&args[0]))?;
    let open_ms = started.elapsed().as_secs_f64() * 1000.0;
    if first == 0 || count == 0 || first > pages.len() || count > pages.len() - first + 1 {
        return Err("Requested page range is outside the document".into());
    }
    std::fs::create_dir_all(&output).map_err(|error| error.to_string())?;
    let mut measurements = Vec::new();
    for (index, page) in pages.iter().enumerate().skip(first - 1).take(count) {
        let started = Instant::now();
        let text = page.text();
        let text_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let image = page.render()?;
        let render_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let image = if text.is_empty() {
            recognition::straighten(image)
        } else {
            image
        };
        let straighten_ms = started.elapsed().as_secs_f64() * 1000.0;
        let started = Instant::now();
        let mut stage_started = Instant::now();
        let mut previous = None;
        let mut stages = Vec::new();
        let mut previous_staff = None;
        let mut staff_started = Instant::now();
        let mut staff_steps = Vec::new();
        let mut operations = Vec::new();
        let score = recognition::recognize_with_timing(
            &image,
            text,
            recognition::RecognitionOptions::default(),
            workers,
            |step| {
                let now = Instant::now();
                if let Some((stage, staff)) = previous_staff {
                    staff_steps.push(json!({"stage": stage, "staff": staff,
                        "ms": now.duration_since(staff_started).as_secs_f64() * 1000.0}));
                }
                previous_staff = step.staff.map(|(staff, _)| (step.stage, staff));
                staff_started = now;
                if step.staff.is_none() {
                    if let Some(stage) = previous {
                        let ms = now.duration_since(stage_started).as_secs_f64() * 1000.0;
                        stages.push(json!({"stage": stage, "ms": ms}));
                        eprintln!("Page {}: {stage}: {ms:.1} ms", index + 1);
                    }
                    stage_started = now;
                    previous = Some(step.stage);
                }
            },
            |timing| {
                operations.push(json!({
                    "operation": timing.operation, "staff": timing.staff,
                    "ms": timing.elapsed.as_secs_f64() * 1000.0,
                }))
            },
        )?;
        let recognition_ms = started.elapsed().as_secs_f64() * 1000.0;
        score.validate()?;
        let measurement = json!({
            "page": index + 1, "width": image.width(), "height": image.height(),
            "text_ms": text_ms, "render_ms": render_ms, "straighten_ms": straighten_ms,
            "recognition_ms": recognition_ms, "stages": stages,
            "staff_steps": staff_steps,
            "staff_workers": workers, "operations": operations,
            "staves": score.staves.len(), "notes": score.notes.len(),
        });
        println!("{measurement}");
        measurements.push(measurement);
        std::fs::write(
            output.join(format!("page-{}.json", index + 1)),
            serde_json::to_vec(&score).map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?;
    }
    std::fs::write(
        output.join("timings.json"),
        serde_json::to_vec_pretty(&json!({"open_ms": open_ms, "pages": measurements}))
            .map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    Ok(())
}
