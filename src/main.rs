use clap::{Parser, Subcommand};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

/// UwUDash: a homelab dashboard.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// Where the database and the key live.
    #[arg(long, env = "UWUDASH_DATA", default_value = "data", global = true)]
    data: PathBuf,
    #[arg(long, env = "UWUDASH_LISTEN", default_value = "0.0.0.0:8080", global = true)]
    listen: SocketAddr,
    /// The address the dashboard is opened at.
    #[arg(long, env = "UWUDASH_ORIGIN", default_value = "http://localhost:8080", global = true)]
    origin: String,
    /// A Homarr database to import from on the first start.
    #[arg(long, env = "UWUDASH_HOMARR_DB", global = true)]
    homarr_db: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Run the server (the default).
    Serve,
    /// Ask the running server whether it is well: the container's health check.
    Health,
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    if let Some(Command::Health) = cli.command {
        return health(cli.listen);
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,uwudash=info".into()),
        )
        // Colours only on a terminal: `docker logs` and journald show the escape codes as text.
        .with_ansi(std::io::IsTerminal::is_terminal(&std::io::stdout()))
        .init();
    let config = uwudash::Config {
        data: cli.data,
        listen: cli.listen,
        origin: cli.origin.trim_end_matches('/').to_string(),
        homarr_db: cli.homarr_db,
        hash_cost: Default::default(),
        ping: true,
    };
    tokio::runtime::Builder::new_multi_thread().enable_all().build()?.block_on(uwudash::serve(config))
}

/// Ask `/api/health` on loopback, plain HTTP: the image has no shell and no curl.
fn health(listen: SocketAddr) -> anyhow::Result<()> {
    use std::io::{Read, Write};
    let mut local = listen;
    if local.ip().is_unspecified() {
        local.set_ip(if local.is_ipv4() { [127, 0, 0, 1].into() } else { std::net::Ipv6Addr::LOCALHOST.into() });
    }
    let mut stream = std::net::TcpStream::connect_timeout(&local, Duration::from_secs(3))?;
    stream.set_read_timeout(Some(Duration::from_secs(3)))?;
    stream.write_all(b"GET /api/health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer)?;
    if answer.starts_with("HTTP/1.1 200") && answer.contains("\"ok\":true") {
        println!("ok");
        Ok(())
    } else {
        anyhow::bail!("the server answered: {}", answer.lines().next().unwrap_or_default())
    }
}
