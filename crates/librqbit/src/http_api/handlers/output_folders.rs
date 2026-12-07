use std::path::PathBuf;

use anyhow::Context;
use axum::{
    Json,
    extract::{Query, State},
    response::IntoResponse,
};
use http::StatusCode;
use serde::{Deserialize, Serialize};

use super::ApiState;
use crate::{OutputDir, WithStatus, api::Result, output_dirs::validate_within_allowed};

#[derive(Serialize)]
pub struct OutputFoldersResponse {
    default: String,
    folders: Vec<OutputDir>,
}

pub async fn h_output_folders(State(state): State<ApiState>) -> Result<impl IntoResponse> {
    let session = state.api.session();
    Ok(Json(OutputFoldersResponse {
        default: session.default_output_folder().display().to_string(),
        folders: session.allowed_output_dirs().to_vec(),
    }))
}

#[derive(Deserialize)]
pub struct BrowseQuery {
    pub(crate) path: PathBuf,
}

#[derive(Serialize)]
pub struct BrowseDirEntry {
    name: String,
    path: PathBuf,
}

#[derive(Serialize)]
pub struct BrowseResponse {
    path: PathBuf,
    parent: Option<PathBuf>,
    dirs: Vec<BrowseDirEntry>,
}

fn allowed_roots(state: &ApiState) -> Result<Vec<PathBuf>> {
    let allowed = state.api.session().allowed_output_dirs();
    if allowed.is_empty() {
        return Err((
            StatusCode::FORBIDDEN,
            "no allowed output directories configured",
        )
            .into());
    }
    Ok(allowed.iter().map(|d| d.path.clone()).collect())
}

pub async fn h_output_folders_browse(
    State(state): State<ApiState>,
    Query(query): Query<BrowseQuery>,
) -> Result<impl IntoResponse> {
    let roots = allowed_roots(&state)?;

    let path = query
        .path
        .canonicalize()
        .with_context(|| format!("path {} does not exist", query.path.display()))
        .with_status(StatusCode::BAD_REQUEST)?;
    let path = validate_within_allowed(&roots, &path).with_status(StatusCode::BAD_REQUEST)?;
    if !path.is_dir() {
        return Err((StatusCode::BAD_REQUEST, "path is not a directory").into());
    }

    let mut read_dir = tokio::fs::read_dir(&path)
        .await
        .with_context(|| format!("error reading directory {}", path.display()))?;
    let mut dirs = Vec::new();
    while let Some(entry) = read_dir
        .next_entry()
        .await
        .context("error reading directory")?
    {
        let Ok(file_type) = entry.file_type().await else {
            continue;
        };
        if !file_type.is_dir() {
            continue;
        }
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        dirs.push(BrowseDirEntry {
            path: path.join(&name),
            name,
        });
    }
    dirs.sort_by_key(|d| d.name.to_lowercase());

    let parent = if roots.contains(&path) {
        None
    } else {
        path.parent().map(|p| p.to_path_buf())
    };

    Ok(Json(BrowseResponse { path, parent, dirs }))
}

#[derive(Deserialize)]
pub struct MkdirRequest {
    pub(crate) path: PathBuf,
}

#[derive(Serialize)]
pub struct MkdirResponse {
    path: PathBuf,
}

pub async fn h_output_folders_mkdir(
    State(state): State<ApiState>,
    Json(req): Json<MkdirRequest>,
) -> Result<impl IntoResponse> {
    let roots = allowed_roots(&state)?;
    let path = validate_within_allowed(&roots, &req.path).with_status(StatusCode::BAD_REQUEST)?;
    tokio::fs::create_dir_all(&path)
        .await
        .with_context(|| format!("error creating directory {}", path.display()))?;
    Ok(Json(MkdirResponse { path }))
}
