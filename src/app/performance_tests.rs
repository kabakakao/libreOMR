use super::*;

fn large_score_app() -> App {
    let mut app = tests::demo_app();
    let original = app.page.score.clone();
    app.page.score = Score::default();
    for index in 0..40 {
        let mut staff = original.staves[0].clone();
        let offset = index as f32 * 180.0;
        for line in &mut staff.lines {
            *line += offset;
        }
        app.page.score.staves.push(staff);
        for note in original.notes.iter().filter(|note| note.staff == 0) {
            let mut note = note.clone();
            note.staff = index;
            note.y += offset;
            app.page.score.notes.push(note);
        }
    }
    app.page.image = GrayImage::from_pixel(1200, 7500, image::Luma([255]));
    app.page.preview = crate::preview::Preview::fitted();
    app
}

#[test]
#[ignore = "manual UI timing; run with --ignored --nocapture"]
fn performance_large_score_frames() {
    let context = egui::Context::default();
    App::configure_style(&context);
    let mut app = large_score_app();
    let mut frame = || {
        context.run(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0))),
                ..Default::default()
            },
            |context| {
                app.preview(context);
                app.canvas(context);
            },
        )
    };
    for _ in 0..5 {
        let _ = frame();
    }
    let start = std::time::Instant::now();
    for _ in 0..100 {
        let _ = frame();
    }
    eprintln!("40 staves, 100 UI frames: {:?}", start.elapsed());
}

#[test]
#[ignore = "manual document/status timing; optional LIBREOMR_PERF_SCORE is a score JSON snapshot"]
fn performance_large_document_checks_and_status_frames() {
    let mut fixture = large_score_app();
    let score = std::env::var_os("LIBREOMR_PERF_SCORE").map_or_else(
        || fixture.page.score.clone(),
        |path| serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap(),
    );
    for count in [1, 8, 22, 44] {
        fixture.apply_loaded(
            Loaded {
                pages: (0..count)
                    .map(|index| LoadedPage {
                        image: GrayImage::from_pixel(120, 160, image::Luma([255])),
                        score: score.clone(),
                        name: index.to_string(),
                    })
                    .collect(),
                path: None,
            },
            JobMode::ReplaceDocument,
        );
        let started = std::time::Instant::now();
        fixture.refresh_problems();
        let checks = started.elapsed();
        let context = egui::Context::default();
        App::configure_style(&context);
        for show in [false, true] {
            fixture.problems.show = show;
            let mut frame = || {
                context.run(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            Pos2::ZERO,
                            Vec2::new(1280.0, 820.0),
                        )),
                        ..Default::default()
                    },
                    |ctx| {
                        fixture.problem_status(ctx);
                        fixture.problem_panel(ctx);
                    },
                )
            };
            for _ in 0..5 {
                let _ = frame();
            }
            let started = std::time::Instant::now();
            for _ in 0..100 {
                let _ = frame();
            }
            eprintln!(
                "{count} pages; checks {checks:?}; problem list {show}; 100 status frames {:?}",
                started.elapsed()
            );
        }
    }
}

fn render_preview(app: &mut App, context: &egui::Context) {
    let _ = context.run(
        egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1280.0, 820.0))),
            ..Default::default()
        },
        |context| app.preview(context),
    );
}

#[test]
fn layout_cache_survives_navigation_and_updates_after_edit_undo_and_redo() {
    let context = egui::Context::default();
    App::configure_style(&context);
    let mut app = tests::demo_app();
    render_preview(&mut app, &context);
    let builds = app.page.preview.layout_builds;
    assert_eq!(builds, 1);
    app.select_object(Some(Object::Note(0)));
    app.page.preview.zoom_by(1.25);
    render_preview(&mut app, &context);
    render_preview(&mut app, &context);
    assert_eq!(app.page.preview.layout_builds, builds);

    app.snapshot();
    app.page.score.notes[0].dots = 2;
    render_preview(&mut app, &context);
    assert_eq!(app.page.preview.layout_builds, builds + 1);
    app.undo();
    render_preview(&mut app, &context);
    assert_eq!(app.page.preview.layout_builds, builds + 2);
    app.redo();
    render_preview(&mut app, &context);
    assert_eq!(app.page.preview.layout_builds, builds + 3);

    context.set_pixels_per_point(1.5);
    render_preview(&mut app, &context);
    assert!(app.page.preview.layout_builds > builds + 3);
}

#[test]
fn switching_pages_releases_inactive_textures_and_recreates_them_on_return() {
    let context = egui::Context::default();
    App::configure_style(&context);
    let mut app = tests::demo_app();
    let score = app.page.score.clone();
    app.apply_loaded(
        Loaded {
            pages: (0..3)
                .map(|index| LoadedPage {
                    image: GrayImage::from_pixel(120, 160, image::Luma([index])),
                    score: score.clone(),
                    name: index.to_string(),
                })
                .collect(),
            path: None,
        },
        JobMode::ReplaceDocument,
    );
    for page in [0, 1, 2, 0] {
        app.switch_page(page);
        let _ = context.run(Default::default(), |context| app.canvas(context));
        app.page.texture.finish(&context);
        render_preview(&mut app, &context);
        assert!(app.page.texture.as_ref().is_some());
        assert_eq!(app.page.image.get_pixel(0, 0)[0], page as u8);
        assert!(
            app.pages
                .iter()
                .flatten()
                .all(|p| !p.texture.is_requested())
        );
        assert_eq!(
            context
                .tex_manager()
                .read()
                .allocated()
                .filter(|(_, meta)| meta.name == "score")
                .count(),
            1,
        );
    }
}

#[test]
fn progress_images_are_bounded_and_preserve_original_coordinates_and_small_images() {
    for (width, height, expected) in [
        (4000, 6000, (1066, 1600)),
        (6000, 4000, (1600, 1066)),
        (100, 200, (100, 200)),
    ] {
        let image = GrayImage::from_pixel(width, height, image::Luma([123]));
        let preview = ImagePreview::new(&image);
        assert_eq!(preview.image.dimensions(), expected);
        assert_eq!(preview.size, Vec2::new(width as f32, height as f32));
        assert!(preview.image.as_raw().len() <= 1600 * 1600);
        assert!(preview.image.pixels().all(|pixel| pixel[0] == 123));
        assert_eq!(image.dimensions(), (width, height));
    }
}
