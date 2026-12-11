use std::path::PathBuf;

use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let cache_file = PathBuf::from("example_cache.json");

    let cache_key = std::env::args()
        .nth(1)
        .unwrap_or("example@example.com".to_owned());

    let auth_result = azalea_auth::auth(
        &cache_key,
        azalea_auth::AuthOpts {
            cache_file: Some(cache_file),
            ..Default::default()
        },
    )
    .await
    .unwrap();

    println!("{auth_result:?}");
}
