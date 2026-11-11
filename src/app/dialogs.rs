use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll, Wake, Waker},
};

use super::*;

#[derive(Clone, Copy)]
pub(super) enum DiscardAction {
    OpenImages,
    OpenProject,
    RecognizeAgain,
    LoadDemo,
    Close,
}

#[derive(Clone, Copy)]
pub(super) enum Request {
    Confirm(DiscardAction),
    Images(JobMode),
    OpenProject,
    SaveProject,
    ExportMusicxml,
}

enum Answer {
    Confirm(bool),
    Images(Vec<PathBuf>),
    Path(Option<PathBuf>),
}

pub(super) struct Dialog {
    request: Request,
    future: Option<Pin<Box<dyn Future<Output = Answer>>>>,
}

struct Repaint(egui::Context);

impl Wake for Repaint {
    fn wake(self: Arc<Self>) {
        self.0.request_repaint();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.0.request_repaint();
    }
}

impl App {
    pub(super) fn request_dialog(&mut self, request: Request) {
        // Keep one dialog and its continuation alive until it has an answer.
        if self.dialog.is_none() {
            self.dialog = Some(Dialog {
                request,
                future: None,
            });
        }
    }

    pub(super) fn confirm_discard(&mut self, context: &egui::Context, action: DiscardAction) {
        if self.dialog.is_some() {
            return;
        }
        if self.dirty {
            self.request_dialog(Request::Confirm(action));
        } else {
            self.after_discard(context, action);
        }
    }

    fn after_discard(&mut self, context: &egui::Context, action: DiscardAction) {
        match action {
            DiscardAction::OpenImages => {
                self.request_dialog(Request::Images(JobMode::ReplaceDocument));
            }
            DiscardAction::OpenProject => self.request_dialog(Request::OpenProject),
            DiscardAction::RecognizeAgain => {
                let image = self.page.image.clone();
                let name = self.page.name.clone();
                let text = self.page.score.source_text.clone();
                self.start_job(context, JobMode::ReplacePage, move |reporter| {
                    let image = if text.is_empty() {
                        reporter.straighten(image)
                    } else {
                        image
                    };
                    let score = reporter.recognize_with_text(&image, text)?;
                    Ok(Loaded::single(image, score, name))
                });
            }
            DiscardAction::LoadDemo => {
                self.start_job(context, JobMode::ReplaceDocument, |reporter| {
                    let image = recognition::demo_image();
                    let score = reporter.recognize(&image);
                    Ok(Loaded::single(
                        image,
                        score,
                        i18n::tr("Demonstration").into(),
                    ))
                });
            }
            DiscardAction::Close => {
                self.close_confirmed = true;
                context.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub(super) fn poll_dialog(&mut self, context: &egui::Context) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        let answer = dialog.future.as_mut().map(|future| {
            let waker = Waker::from(Arc::new(Repaint(context.clone())));
            future.as_mut().poll(&mut Context::from_waker(&waker))
        });
        match answer {
            Some(Poll::Ready(answer)) => match (dialog.request, answer) {
                (Request::Confirm(action), Answer::Confirm(true)) => {
                    self.after_discard(context, action);
                }
                (Request::Images(mode), Answer::Images(paths)) if !paths.is_empty() => {
                    self.queue_images(paths, mode);
                    self.start_next_import(context);
                }
                (Request::OpenProject, Answer::Path(Some(path))) => {
                    self.start_job(context, JobMode::ReplaceDocument, move |reporter| {
                        reporter.send(JobEvent::Status(i18n::tr("Load project")));
                        Self::read_project(&path)
                    });
                }
                (Request::SaveProject, Answer::Path(Some(path))) => self.save_project_to(path),
                (Request::ExportMusicxml, Answer::Path(Some(path))) => {
                    self.export_musicxml_to(path)
                }
                _ => {} // Cancellation leaves the document and its dirty flag intact.
            },
            _ => self.dialog = Some(dialog),
        }
    }

    pub(super) fn show_dialog(&mut self, context: &egui::Context, frame: &eframe::Frame) {
        let Some(mut dialog) = self.dialog.take() else {
            return;
        };
        if dialog.future.is_none() {
            // Always attach to the running window. On macOS rfd uses a sheet;
            // a synchronous runModal here would re-enter winit's event handler.
            dialog.future = Some(match dialog.request {
                Request::Confirm(_) => {
                    let future = rfd::AsyncMessageDialog::new()
                        .set_parent(frame)
                        .set_title(i18n::tr("Unsaved changes"))
                        .set_description(i18n::tr("Discard changes?"))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show();
                    Box::pin(async move {
                        Answer::Confirm(future.await == rfd::MessageDialogResult::Yes)
                    })
                }
                Request::Images(mode) => {
                    let future = rfd::AsyncFileDialog::new()
                        .set_parent(frame)
                        .set_title(if matches!(mode, JobMode::AppendPages) {
                            i18n::tr("Add pages")
                        } else {
                            i18n::tr("Open images and documents")
                        })
                        .add_filter(
                            i18n::tr("Score images and documents"),
                            &["pdf", "png", "jpg", "jpeg", "tif", "tiff", "bmp"],
                        )
                        .pick_files();
                    Box::pin(async move {
                        Answer::Images(
                            future
                                .await
                                .unwrap_or_default()
                                .into_iter()
                                .map(|file| file.path().to_path_buf())
                                .collect(),
                        )
                    })
                }
                Request::OpenProject => {
                    let future = rfd::AsyncFileDialog::new()
                        .set_parent(frame)
                        .add_filter(i18n::tr("libreOMR project"), &["json"])
                        .pick_file();
                    Box::pin(async move {
                        Answer::Path(future.await.map(|file| file.path().to_path_buf()))
                    })
                }
                Request::SaveProject => {
                    let future = rfd::AsyncFileDialog::new()
                        .set_parent(frame)
                        .add_filter(i18n::tr("libreOMR project"), &["json"])
                        .set_file_name("score.libreomr.json")
                        .save_file();
                    Box::pin(async move {
                        Answer::Path(future.await.map(|file| file.path().to_path_buf()))
                    })
                }
                Request::ExportMusicxml => {
                    let filename = std::path::Path::new(&self.page_at(0).name)
                        .file_stem()
                        .and_then(|stem| stem.to_str())
                        .unwrap_or("score");
                    let future = rfd::AsyncFileDialog::new()
                        .set_parent(frame)
                        .add_filter("MusicXML", &["musicxml", "xml"])
                        .set_file_name(format!("{filename}.musicxml"))
                        .save_file();
                    Box::pin(async move {
                        Answer::Path(future.await.map(|file| file.path().to_path_buf()))
                    })
                }
            });
            // Poll once in the next frame to register the repaint waker.
            context.request_repaint();
        }
        self.dialog = Some(dialog);
        // Preserve modal input behavior on platforms where the native dialog
        // does not block its parent. Continue painting and polling background jobs.
        egui::Modal::new(egui::Id::new("native_dialog"))
            .frame(egui::Frame::NONE)
            .backdrop_color(Color32::TRANSPARENT)
            .show(context, |_| {});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    type DeferredState = Arc<Mutex<(Option<Answer>, Option<Waker>)>>;

    fn defer(app: &mut App) -> DeferredState {
        let state: DeferredState = Arc::default();
        let pending = state.clone();
        app.dialog.as_mut().expect("requested dialog").future =
            Some(Box::pin(std::future::poll_fn(move |context| {
                let mut state = pending.lock().unwrap();
                match state.0.take() {
                    Some(answer) => Poll::Ready(answer),
                    None => {
                        state.1 = Some(context.waker().clone());
                        Poll::Pending
                    }
                }
            })));
        state
    }

    fn answer(state: DeferredState, answer: Answer) {
        let mut state = state.lock().unwrap();
        state.0 = Some(answer);
        state.1.take().expect("dialog was polled").wake();
    }

    #[test]
    fn delayed_dialog_cancellation_preserves_corrections_and_rejects_other_requests() {
        let context = egui::Context::default();
        let mut app = super::super::tests::demo_app();
        app.dirty = true;
        app.page.score.notes[0].dots = 2;
        app.project_path = Some("original.libreomr.json".into());
        let score = serde_json::to_value(&app.page.score).unwrap();
        for request in [
            Request::Images(JobMode::ReplaceDocument),
            Request::Images(JobMode::AppendPages),
            Request::OpenProject,
            Request::SaveProject,
            Request::ExportMusicxml,
        ] {
            app.request_dialog(request);
            let state = defer(&mut app);
            app.poll_dialog(&context);
            assert!(app.dialog.is_some());
            assert!(app.pending.is_none());
            app.confirm_discard(&context, DiscardAction::LoadDemo);
            app.export_musicxml();
            let cancelled = if matches!(request, Request::Images(_)) {
                Answer::Images(Vec::new())
            } else {
                Answer::Path(None)
            };
            answer(state, cancelled);
            app.poll_dialog(&context);
            assert!(app.dialog.is_none());
            assert!(app.pending.is_none());
            assert!(app.dirty);
            assert_eq!(app.project_path, Some("original.libreomr.json".into()));
            assert_eq!(serde_json::to_value(&app.page.score).unwrap(), score);
        }
    }

    #[test]
    fn discard_confirmation_waits_before_opening_and_keeps_changes_if_picker_is_cancelled() {
        let context = egui::Context::default();
        let mut app = super::super::tests::demo_app();
        app.dirty = true;
        for project in [false, true] {
            if project {
                app.open_project(&context);
            } else {
                app.open_image(&context);
            }
            let state = defer(&mut app);
            app.poll_dialog(&context);
            assert!(app.pending.is_none());
            answer(state, Answer::Confirm(true));
            app.poll_dialog(&context);
            assert!(matches!(
                app.dialog.as_ref().unwrap().request,
                Request::Images(JobMode::ReplaceDocument) | Request::OpenProject
            ));
            assert!(app.dirty);
            let state = defer(&mut app);
            app.poll_dialog(&context);
            answer(
                state,
                if project {
                    Answer::Path(None)
                } else {
                    Answer::Images(vec![])
                },
            );
            app.poll_dialog(&context);
            assert!(app.dialog.is_none());
            assert!(app.dirty);
            assert_eq!(app.pages.len(), 1);
        }
    }

    #[test]
    fn declining_discard_never_starts_the_requested_action() {
        let context = egui::Context::default();
        let mut app = super::super::tests::demo_app();
        app.dirty = true;
        for action in [
            DiscardAction::OpenImages,
            DiscardAction::OpenProject,
            DiscardAction::RecognizeAgain,
            DiscardAction::LoadDemo,
            DiscardAction::Close,
        ] {
            app.confirm_discard(&context, action);
            let state = defer(&mut app);
            app.poll_dialog(&context);
            answer(state, Answer::Confirm(false));
            app.poll_dialog(&context);
            assert!(app.dialog.is_none());
            assert!(app.pending.is_none());
            assert!(!app.close_confirmed);
            assert!(app.dirty);
        }
        app.confirm_discard(&context, DiscardAction::Close);
        let state = defer(&mut app);
        app.poll_dialog(&context);
        answer(state, Answer::Confirm(true));
        let output = context.run(Default::default(), |context| app.poll_dialog(context));
        assert!(app.close_confirmed);
        assert!(
            output.viewport_output[&egui::ViewportId::ROOT]
                .commands
                .contains(&egui::ViewportCommand::Close)
        );
    }

    #[test]
    fn delayed_image_selection_preserves_order_and_applies_replace_or_append() {
        let context = egui::Context::default();
        for mode in [JobMode::ReplaceDocument, JobMode::AppendPages] {
            let mut app = super::super::tests::demo_app();
            let original_id = app.page.id;
            app.project_path = Some("original.libreomr.json".into());
            let directory = tempfile::tempdir().unwrap();
            let paths = ["first.png", "second.png"].map(|name| directory.path().join(name));
            app.request_dialog(Request::Images(mode));
            let state = defer(&mut app);
            app.poll_dialog(&context);
            assert_eq!(app.pages.len(), 1);
            assert!(app.running_import.is_none());
            answer(state, Answer::Images(paths.to_vec()));
            app.poll_dialog(&context);
            let append = matches!(mode, JobMode::AppendPages);
            assert_eq!(app.pages.len(), if append { 3 } else { 2 });
            assert_eq!(app.page_at(usize::from(append)).name, "first.png");
            assert_eq!(app.page_at(usize::from(append) + 1).name, "second.png");
            assert!(app.running_import.is_some());
            assert_eq!(app.import_queue.len(), 1);
            assert_eq!(app.project_path.is_some(), append);
            assert_eq!(app.page.id == original_id, append);
            assert!(app.dirty);
            assert!(app.dialog.is_none());
        }
    }

    #[test]
    fn delayed_save_and_export_write_only_after_a_path_is_selected() {
        let context = egui::Context::default();
        let mut app = super::super::tests::demo_app();
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("project.json");
        app.dirty = true;
        app.save_project();
        let state = defer(&mut app);
        app.poll_dialog(&context);
        assert!(!path.exists());
        assert!(app.dirty);
        answer(state, Answer::Path(Some(path.clone())));
        app.poll_dialog(&context);
        assert_eq!(App::read_project(&path).unwrap().pages.len(), 1);
        assert_eq!(app.project_path, Some(path));
        assert!(!app.dirty);

        app.dirty = true;
        let path = directory.path().join("score.musicxml");
        app.export_musicxml();
        let state = defer(&mut app);
        app.poll_dialog(&context);
        assert!(!path.exists());
        answer(state, Answer::Path(Some(path.clone())));
        app.poll_dialog(&context);
        assert!(!app.status_error, "{}", app.status);
        assert!(
            std::fs::read_to_string(path)
                .unwrap()
                .contains("<score-partwise")
        );
        assert!(app.dirty);
    }
}
