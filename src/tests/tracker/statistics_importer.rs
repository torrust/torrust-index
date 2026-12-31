//! # Tracker statistics importer tests
//!
//! | Test | What it covers |
//! |------|----------------|
//! | `it_should_persist_completed_downloads_when_importing_outdated_torrent_statistics` | Batch import of torrents not updated since a threshold stores the tracker `completed` value. |
//! | `it_should_persist_completed_downloads_when_importing_one_torrent_statistics` | Single torrent import stores the tracker `completed` value. |
//! | `it_should_default_completed_to_zero_and_replace_it_when_tracker_info_is_updated` | Old rows default to zero, updates replace `completed`, large values survive, and list/details responses include it. |

use std::str::FromStr;
use std::sync::Arc;

use axum::routing::get;
use axum::{Json, Router};
use chrono::Utc;
use serde_json::json;
use sqlx::query;
use tempfile::TempDir;
use tokio::net::TcpListener;
use torrust_info_hash::InfoHash;
use url::Url;

use crate::config::Configuration;
use crate::databases::database::{Database, Sorting};
use crate::databases::sqlite::Sqlite;
use crate::models::response::TorrentResponse;
use crate::services::torrent::CanonicalInfoHashGroup;
use crate::tracker::service::Service;
use crate::tracker::statistics_importer::StatisticsImporter;

const INFO_HASH: &str = "0123456789abcdef0123456789abcdef01234567";
const TRACKER_URL: &str = "udp://tracker.example.com:6969/announce";

/// Create a migrated `SQLite` database with one uploader, torrent and torrent info row.
///
/// The returned directory must stay alive while the database is in use.
async fn sqlite_database_with_one_torrent() -> (TempDir, Arc<Box<dyn Database>>, sqlx::SqlitePool) {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("test.db");
    let connect_url = format!("sqlite://{}?mode=rwc", path.to_string_lossy().replace('\\', "/"));

    let sqlite = Sqlite::new(&connect_url).await;
    let pool = sqlite.pool.clone();

    query("INSERT INTO torrust_users (user_id, date_registered) VALUES (1, '2024-01-01 00:00:00')")
        .execute(&pool)
        .await
        .unwrap();
    query("INSERT INTO torrust_user_profiles (user_id, username) VALUES (1, 'test-user')")
        .execute(&pool)
        .await
        .unwrap();
    query(
        "INSERT INTO torrust_torrents (torrent_id, uploader_id, category_id, info_hash, size, name, pieces, piece_length, date_uploaded) \
         VALUES (1, 1, NULL, ?, 1, 'test-torrent', '00', 16384, '2024-01-01 00:00:00')",
    )
    .bind(INFO_HASH)
    .execute(&pool)
    .await
    .unwrap();
    query("INSERT INTO torrust_torrent_info (torrent_id, title, description) VALUES (1, 'Test torrent', 'Test description')")
        .execute(&pool)
        .await
        .unwrap();

    let database: Arc<Box<dyn Database>> = Arc::new(Box::new(sqlite));

    (directory, database, pool)
}

/// Start a fake tracker API serving `GET /api/v1/torrents` with one torrent.
async fn fake_tracker_for_batch_import() -> (tokio::task::JoinHandle<()>, std::net::SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();

    let app = Router::new().route(
        "/api/v1/torrents",
        get(|| async {
            Json(json!([{
                "info_hash": INFO_HASH,
                "seeders": 12,
                "completed": 34,
                "leechers": 56
            }]))
        }),
    );

    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    (server, address)
}

/// Start a fake tracker API serving `GET /api/v1/torrent/{info_hash}` with one torrent.
async fn fake_tracker_for_single_import() -> (tokio::task::JoinHandle<()>, std::net::SocketAddr) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();

    let app = Router::new().route(
        &format!("/api/v1/torrent/{INFO_HASH}"),
        get(|| async {
            Json(json!({
                "info_hash": INFO_HASH,
                "seeders": 21,
                "completed": 43,
                "leechers": 65,
                "peers": []
            }))
        }),
    );

    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    (server, address)
}

async fn configuration_pointing_to_tracker(tracker_address: std::net::SocketAddr) -> Arc<Configuration> {
    let configuration = Arc::new(Configuration::for_tests());
    {
        let mut settings = configuration.settings.write().await;
        settings.tracker.api_url = Url::parse(&format!("http://{tracker_address}")).unwrap();
    }
    configuration
}

#[tokio::test]
async fn it_should_persist_completed_downloads_when_importing_outdated_torrent_statistics() {
    let (_directory, database, _pool) = sqlite_database_with_one_torrent().await;
    let (server, address) = fake_tracker_for_batch_import().await;
    let configuration = configuration_pointing_to_tracker(address).await;

    let tracker_service = Arc::new(Service::new(configuration.clone(), database.clone()).await);
    let importer = StatisticsImporter::new(configuration, tracker_service, database.clone()).await;

    importer
        .import_torrents_statistics_not_updated_since(Utc::now(), 10)
        .await
        .unwrap();

    let listing = database.get_torrent_listing_from_id(1).await.unwrap();
    assert_eq!(listing.seeders, 12);
    assert_eq!(listing.leechers, 56);
    assert_eq!(listing.completed, 34);

    server.abort();
}

#[tokio::test]
async fn it_should_persist_completed_downloads_when_importing_one_torrent_statistics() {
    let (_directory, database, _pool) = sqlite_database_with_one_torrent().await;
    let (server, address) = fake_tracker_for_single_import().await;
    let configuration = configuration_pointing_to_tracker(address).await;

    let tracker_service = Arc::new(Service::new(configuration.clone(), database.clone()).await);
    let importer = StatisticsImporter::new(configuration, tracker_service, database.clone()).await;

    let torrent_info = importer.import_torrent_statistics(1, INFO_HASH).await.unwrap();

    assert_eq!(torrent_info.completed, 43);

    let listing = database.get_torrent_listing_from_id(1).await.unwrap();
    assert_eq!(listing.seeders, 21);
    assert_eq!(listing.leechers, 65);
    assert_eq!(listing.completed, 43);

    server.abort();
}

#[tokio::test]
async fn it_should_default_completed_to_zero_and_replace_it_when_tracker_info_is_updated() {
    let (_directory, database, pool) = sqlite_database_with_one_torrent().await;

    // A torrent without statistics rows reports zero for every counter.
    let listing = database.get_torrent_listing_from_id(1).await.unwrap();
    assert_eq!((listing.seeders, listing.leechers, listing.completed), (0, 0, 0));

    // Simulate a row written before the `completed` column existed: the new column must default to zero.
    query("INSERT INTO torrust_torrent_tracker_stats (torrent_id, tracker_url, seeders, leechers) VALUES (1, ?, 3, 4)")
        .bind(TRACKER_URL)
        .execute(&pool)
        .await
        .unwrap();

    let info_hash = InfoHash::from_str(INFO_HASH).unwrap();

    for listing in [
        database.get_torrent_listing_from_id(1).await.unwrap(),
        database.get_torrent_listing_from_info_hash(&info_hash).await.unwrap(),
        database
            .get_torrents_search_sorted_paginated(&None, &None, &None, &Sorting::UploadedDesc, 0, 10)
            .await
            .unwrap()
            .results
            .remove(0),
    ] {
        assert_eq!((listing.seeders, listing.leechers, listing.completed), (3, 4, 0));
    }

    let tracker_url = Url::parse(TRACKER_URL).unwrap();

    // `completed` is cumulative and can exceed the 32-bit range.
    database
        .update_tracker_info(1, &tracker_url, 5, 6, 5_000_000_000)
        .await
        .unwrap();

    let listing = database.get_torrent_listing_from_id(1).await.unwrap();
    assert_eq!((listing.seeders, listing.leechers, listing.completed), (5, 6, 5_000_000_000));

    let torrents_response = database
        .get_torrents_search_sorted_paginated(&None, &None, &None, &Sorting::UploadedDesc, 0, 10)
        .await
        .unwrap();
    let list_json = serde_json::to_value(&torrents_response).unwrap();
    assert_eq!(list_json["results"][0]["completed"].as_i64(), Some(5_000_000_000));

    let canonical_info_hash_group = CanonicalInfoHashGroup {
        canonical_info_hash: info_hash,
        original_info_hashes: vec![info_hash],
    };
    let details = TorrentResponse::from_listing(listing, None, &canonical_info_hash_group);
    let details_json = serde_json::to_value(&details).unwrap();
    assert_eq!(details_json["completed"].as_i64(), Some(5_000_000_000));

    // Importing again replaces all the tracker statistics, including `completed`.
    database.update_tracker_info(1, &tracker_url, 7, 8, 9).await.unwrap();

    let listing = database.get_torrent_listing_from_id(1).await.unwrap();
    assert_eq!((listing.seeders, listing.leechers, listing.completed), (7, 8, 9));
}
