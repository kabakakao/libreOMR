//! Input detection and project loading shared by desktop and command-line startup.
use std::{
    fs::File,
    io::{BufRead, BufReader, Cursor, Read},
    path::Path,
};

use image::GrayImage;

use crate::{
    image_import::decode_image,
    model::{ProjectDocument, Score},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputKind {
    Project,
    Sheet,
}

pub struct LoadedPage {
    pub image: GrayImage,
    pub score: Score,
    pub name: String,
}

pub fn detect(path: &Path) -> Result<InputKind, String> {
    let mut reader = BufReader::new(File::open(path).map_err(|error| error.to_string())?);
    let header = reader.fill_buf().map_err(|error| error.to_string())?;
    let json = header
        .iter()
        .copied()
        .find(|byte| !byte.is_ascii_whitespace())
        == Some(b'{');
    Ok(
        if json
            || path
                .extension()
                .is_some_and(|ext| ext.eq_ignore_ascii_case("json"))
        {
            InputKind::Project
        } else {
            InputKind::Sheet
        },
    )
}

pub fn read_project(path: &Path) -> Result<Vec<LoadedPage>, String> {
    const MAX_BYTES: u64 = 256 * 1024 * 1024;
    let file = File::open(path).map_err(|error| error.to_string())?;
    if file.metadata().map_err(|error| error.to_string())?.len() > MAX_BYTES {
        return Err(crate::i18n::tr("Project is larger than 256 MiB.").into());
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| error.to_string())?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(crate::i18n::tr("Project is larger than 256 MiB.").into());
    }
    let project = ProjectDocument::from_json(&bytes)?;
    project
        .pages
        .into_iter()
        .enumerate()
        .map(|(index, page)| {
            let image = decode_image(image::ImageReader::new(Cursor::new(page.image_png)))
                .map_err(|error| {
                    crate::i18n::format(
                        "Page {0}: {error}",
                        &[("0", (index + 1).to_string()), ("error", error)],
                    )
                })?;
            Ok(LoadedPage {
                image,
                score: page.score,
                name: page.image_name,
            })
        })
        .collect()
}
