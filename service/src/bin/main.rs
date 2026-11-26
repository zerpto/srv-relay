use loco_rs::cli;
use migration::Migrator;
use zerpto_relay::app::App;

#[tokio::main]
async fn main() -> loco_rs::Result<()> {
    // Load `.env` before Loco renders `config/*.yaml`, whose `get_env` calls
    // read the process environment. A missing file is fine; real env vars win.
    dotenvy::dotenv().ok();
    cli::main::<App, Migrator>().await
}
