use std::path::{Path, PathBuf};
use std::sync::Arc;

use tempfile::TempDir;

use crate::{
    AddTorrent, AddTorrentOptions, CreateTorrentOptions, OutputDir, Session, SessionOptions,
    create_torrent,
    spawn_utils::BlockingSpawner,
    tests::test_util::{create_default_random_dir_with_torrents, setup_test_logging},
};

async fn make_torrent_bytes() -> bytes::Bytes {
    let tempdir = create_default_random_dir_with_torrents(2, 100 * 1000, Some("rqbit_output_dirs"));
    let torrent = create_torrent(
        tempdir.path(),
        CreateTorrentOptions {
            piece_length: Some(16384),
            ..Default::default()
        },
        &BlockingSpawner::new(1),
    )
    .await
    .unwrap();
    torrent.as_bytes().unwrap()
}

fn output_dir(path: &Path) -> OutputDir {
    OutputDir {
        title: "allowed".to_owned(),
        path: path.to_owned(),
    }
}

async fn make_session(default_output_folder: PathBuf, allowed: Vec<PathBuf>) -> Arc<Session> {
    Session::new_with_opts(
        default_output_folder,
        SessionOptions {
            dht: None,
            disable_local_service_discovery: true,
            allowed_output_dirs: allowed.iter().map(|p| output_dir(p)).collect(),
            ..Default::default()
        },
    )
    .await
    .unwrap()
}

fn add_opts(output_folder: Option<&Path>, sub_folder: Option<&str>) -> AddTorrentOptions {
    AddTorrentOptions {
        overwrite: true,
        output_folder: output_folder.map(|p| p.to_str().unwrap().to_owned()),
        sub_folder: sub_folder.map(|s| s.to_owned()),
        ..Default::default()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn add_with_allowed_subdir_ok() {
    setup_test_logging();
    let torrent_bytes = make_torrent_bytes().await;
    let tmp = TempDir::new().unwrap();
    let allowed = tmp.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    let session = make_session(tmp.path().join("default"), vec![allowed.clone()]).await;

    let sub = allowed.join("sub/dir");
    session
        .add_torrent(
            AddTorrent::TorrentFileBytes(torrent_bytes),
            Some(add_opts(Some(&sub), None)),
        )
        .await
        .unwrap();
    assert!(sub.is_dir());
}

#[tokio::test(flavor = "multi_thread")]
async fn add_with_outside_folder_rejected() {
    setup_test_logging();
    let torrent_bytes = make_torrent_bytes().await;
    let tmp = TempDir::new().unwrap();
    let allowed = tmp.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    let session = make_session(tmp.path().join("default"), vec![allowed]).await;

    let outside = TempDir::new().unwrap();
    let outside_sub = outside.path().join("sub");
    let err = session
        .add_torrent(
            AddTorrent::TorrentFileBytes(torrent_bytes),
            Some(add_opts(Some(&outside_sub), None)),
        )
        .await
        .err()
        .expect("expected error");
    assert!(
        format!("{err:#}").contains("outside of the allowed output directories"),
        "unexpected error: {err:#}"
    );
    assert!(!outside_sub.exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn add_with_dotdot_escape_rejected() {
    setup_test_logging();
    let torrent_bytes = make_torrent_bytes().await;
    let tmp = TempDir::new().unwrap();
    let allowed = tmp.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    let session = make_session(tmp.path().join("default"), vec![allowed.clone()]).await;

    session
        .add_torrent(
            AddTorrent::TorrentFileBytes(torrent_bytes),
            Some(add_opts(Some(&allowed.join("../escape")), None)),
        )
        .await
        .err()
        .expect("expected error");
    assert!(!tmp.path().join("escape").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn add_with_escaping_sub_folder_rejected() {
    setup_test_logging();
    let torrent_bytes = make_torrent_bytes().await;
    let tmp = TempDir::new().unwrap();
    let allowed = tmp.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    let session = make_session(tmp.path().join("default"), vec![allowed]).await;

    session
        .add_torrent(
            AddTorrent::TorrentFileBytes(torrent_bytes),
            Some(add_opts(None, Some("../escape"))),
        )
        .await
        .err()
        .expect("expected error");
    assert!(!tmp.path().join("escape").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn add_with_default_ok() {
    setup_test_logging();
    let torrent_bytes = make_torrent_bytes().await;
    let tmp = TempDir::new().unwrap();
    let allowed = tmp.path().join("allowed");
    std::fs::create_dir_all(&allowed).unwrap();
    let session = make_session(tmp.path().join("default"), vec![allowed]).await;

    session
        .add_torrent(
            AddTorrent::TorrentFileBytes(torrent_bytes),
            Some(add_opts(None, None)),
        )
        .await
        .unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn no_allowed_dirs_no_enforcement() {
    setup_test_logging();
    let torrent_bytes = make_torrent_bytes().await;
    let tmp = TempDir::new().unwrap();
    let session = make_session(tmp.path().join("default"), vec![]).await;

    let outside = TempDir::new().unwrap();
    let sub = outside.path().join("sub");
    session
        .add_torrent(
            AddTorrent::TorrentFileBytes(torrent_bytes),
            Some(add_opts(Some(&sub), None)),
        )
        .await
        .unwrap();
    assert!(sub.is_dir());
}

#[cfg(feature = "http-api")]
mod http_handlers {
    use super::*;
    use crate::http_api::{
        HttpApi,
        handlers::{
            ApiState,
            output_folders::{
                BrowseQuery, MkdirRequest, h_output_folders_browse, h_output_folders_mkdir,
            },
        },
    };
    use axum::{
        Json,
        extract::{Query, State},
        response::IntoResponse,
    };
    use http::StatusCode;

    async fn make_api_state(default_output_folder: PathBuf, allowed: Vec<PathBuf>) -> ApiState {
        let session = make_session(default_output_folder, allowed).await;
        let api = crate::Api::new(
            session,
            None,
            #[cfg(feature = "tracing-subscriber-utils")]
            None,
        );
        Arc::new(HttpApi::new(api, None))
    }

    async fn body_json(resp: impl IntoResponse) -> serde_json::Value {
        let resp = resp.into_response();
        assert_eq!(resp.status(), StatusCode::OK);
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&bytes).unwrap()
    }

    async fn browse(state: &ApiState, path: &Path) -> crate::api::Result<serde_json::Value> {
        let res = h_output_folders_browse(
            State(state.clone()),
            Query(BrowseQuery {
                path: path.to_owned(),
            }),
        )
        .await;
        match res {
            Ok(ok) => Ok(body_json(ok).await),
            Err(e) => Err(e),
        }
    }

    async fn mkdir(state: &ApiState, path: &Path) -> crate::api::Result<()> {
        h_output_folders_mkdir(
            State(state.clone()),
            Json(MkdirRequest {
                path: path.to_owned(),
            }),
        )
        .await
        .map(|_| ())
    }

    fn dir_names(v: &serde_json::Value) -> Vec<String> {
        v["dirs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|d| d["name"].as_str().unwrap().to_owned())
            .collect()
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn browse_forbidden_when_unconfigured() {
        let tmp = TempDir::new().unwrap();
        let state = make_api_state(tmp.path().join("default"), vec![]).await;
        let err = browse(&state, tmp.path()).await.unwrap_err();
        assert_eq!(err.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn browse_lists_subdirs() {
        let tmp = TempDir::new().unwrap();
        let allowed = tmp.path().join("allowed");
        std::fs::create_dir_all(allowed.join("aaa")).unwrap();
        std::fs::create_dir_all(allowed.join("bbb")).unwrap();
        std::fs::write(allowed.join("f.txt"), b"x").unwrap();
        let state = make_api_state(tmp.path().join("default"), vec![allowed.clone()]).await;
        let allowed = allowed.canonicalize().unwrap();

        let v = browse(&state, &allowed).await.unwrap();
        assert_eq!(dir_names(&v), vec!["aaa", "bbb"]);
        assert_eq!(v["parent"], serde_json::Value::Null);

        let v = browse(&state, &allowed.join("aaa")).await.unwrap();
        assert_eq!(
            v["parent"],
            serde_json::to_value(&allowed).unwrap(),
            "parent should be the allowed root"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn browse_outside_rejected() {
        let tmp = TempDir::new().unwrap();
        let allowed = tmp.path().join("allowed");
        std::fs::create_dir_all(&allowed).unwrap();
        let state = make_api_state(tmp.path().join("default"), vec![allowed]).await;

        let outside = TempDir::new().unwrap();
        let err = browse(&state, outside.path()).await.unwrap_err();
        assert_eq!(err.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn browse_nonexistent_bad_request() {
        let tmp = TempDir::new().unwrap();
        let allowed = tmp.path().join("allowed");
        std::fs::create_dir_all(&allowed).unwrap();
        let state = make_api_state(tmp.path().join("default"), vec![allowed.clone()]).await;

        let err = browse(&state, &allowed.join("nope")).await.unwrap_err();
        assert_eq!(err.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn mkdir_creates_nested() {
        let tmp = TempDir::new().unwrap();
        let allowed = tmp.path().join("allowed");
        std::fs::create_dir_all(&allowed).unwrap();
        let state = make_api_state(tmp.path().join("default"), vec![allowed.clone()]).await;

        mkdir(&state, &allowed.join("x/y/z")).await.unwrap();
        assert!(allowed.join("x/y/z").is_dir());

        let v = browse(&state, &allowed.join("x")).await.unwrap();
        assert_eq!(dir_names(&v), vec!["y"]);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn mkdir_outside_rejected() {
        let tmp = TempDir::new().unwrap();
        let allowed = tmp.path().join("allowed");
        std::fs::create_dir_all(&allowed).unwrap();
        let state = make_api_state(tmp.path().join("default"), vec![allowed]).await;

        let outside = TempDir::new().unwrap();
        let target = outside.path().join("evil");
        let err = mkdir(&state, &target).await.unwrap_err();
        assert_eq!(err.status(), StatusCode::BAD_REQUEST);
        assert!(!target.exists());
    }
}
