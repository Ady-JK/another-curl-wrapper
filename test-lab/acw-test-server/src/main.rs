use acw_test_server::{DEFAULT_ADDRESS, DEFAULT_TLS_ADDRESS, TlsIdentity, serve, serve_tls};
use tokio::net::TcpListener;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let plain = TcpListener::bind(DEFAULT_ADDRESS).await?;
    let secure = TcpListener::bind(DEFAULT_TLS_ADDRESS).await?;
    let identity = TlsIdentity::generate()?;

    println!("acw-test-server listening on http://{DEFAULT_ADDRESS}");
    println!("                         and https://{DEFAULT_TLS_ADDRESS} (self-signed, HTTP/2)");

    tokio::try_join!(serve(plain), serve_tls(secure, &identity, true))?;
    Ok(())
}
