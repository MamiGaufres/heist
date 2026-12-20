use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use axum::routing::get;
use axum::serve::ListenerExt;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::TraceLayer;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const DRAIN_TIMEOUT: Duration = Duration::from_secs(10);
const BODY_LIMIT: usize = 16 * 1_024;

pub(crate) async fn serve(
    listener: TcpListener,
    shutdown: CancellationToken,
) -> std::io::Result<()> {
    // Sans Nagle : une petite réponse part sans attendre l'acquittement de la précédente.
    let listener = listener.tap_io(|tcp| {
        if let Err(error) = tcp.set_nodelay(true) {
            tracing::warn!(%error, "TCP_NODELAY not set on accepted connection");
        }
    });
    let server = axum::serve(listener, router())
        .with_graceful_shutdown(shutdown.clone().cancelled_owned())
        .into_future();
    // `axum::serve` attend sans limite la fin des connexions ouvertes.
    let drain_deadline = async {
        shutdown.cancelled().await;
        tokio::time::sleep(DRAIN_TIMEOUT).await;
    };

    tokio::select! {
        result = server => result,
        () = drain_deadline => {
            tracing::warn!("connections still open after the drain timeout");
            Ok(())
        }
    }
}

pub(crate) fn router() -> Router {
    Router::new()
        .route("/health", get(health))
        .layer(RequestBodyLimitLayer::new(BODY_LIMIT))
        .layer(TimeoutLayer::with_status_code(
            StatusCode::SERVICE_UNAVAILABLE,
            REQUEST_TIMEOUT,
        ))
        .layer(TraceLayer::new_for_http().make_span_with(request_span))
}

// Le chemin sans la chaîne de requête, qui peut porter un jeton ou une donnée personnelle.
fn request_span(request: &Request<Body>) -> tracing::Span {
    tracing::debug_span!(
        "request",
        method = %request.method(),
        uri = request.uri().path(),
        version = ?request.version(),
    )
}

async fn health() -> StatusCode {
    StatusCode::NO_CONTENT
}

#[cfg(test)]
mod tests {
    use std::net::SocketAddr;
    use std::time::Duration;

    use axum::body::Body;
    use axum::http::{Request, StatusCode, header};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::{TcpListener, TcpStream};
    use tokio::task::JoinHandle;
    use tokio_util::sync::CancellationToken;
    use tower::ServiceExt;

    use super::{BODY_LIMIT, router, serve};

    const PATIENCE: Duration = Duration::from_secs(60);

    async fn start_server() -> (
        SocketAddr,
        CancellationToken,
        JoinHandle<std::io::Result<()>>,
    ) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let shutdown = CancellationToken::new();
        let server = tokio::spawn(serve(listener, shutdown.clone()));
        (addr, shutdown, server)
    }

    // Une première requête complète prouve que le serveur a accepté la connexion
    // avant qu'elle ne cale au milieu des en-têtes de la suivante.
    async fn stalled_connection(addr: SocketAddr) -> TcpStream {
        let mut stream = TcpStream::connect(addr).await.unwrap();
        stream
            .write_all(b"GET /health HTTP/1.1\r\nhost: heist\r\n\r\n")
            .await
            .unwrap();
        let mut response = Vec::new();
        while !response.windows(4).any(|window| window == b"\r\n\r\n") {
            let mut chunk = [0; 256];
            let read = stream.read(&mut chunk).await.unwrap();
            assert_ne!(read, 0, "connection closed before the first response");
            response.extend_from_slice(&chunk[..read]);
        }
        stream.write_all(b"GET /health HTTP/1.1\r\n").await.unwrap();
        stream
    }

    #[tokio::test(start_paused = true)]
    async fn shutdown_completes_despite_a_stalled_connection() {
        let (addr, shutdown, server) = start_server().await;
        let _stream = stalled_connection(addr).await;

        shutdown.cancel();

        assert!(
            tokio::time::timeout(PATIENCE, server).await.is_ok(),
            "the server never finished shutting down"
        );
    }

    #[tokio::test]
    async fn health_answers_no_content() {
        let request = Request::get("/health").body(Body::empty()).unwrap();

        let response = router().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::NO_CONTENT);
    }

    #[tokio::test]
    async fn a_body_over_the_limit_is_refused() {
        let request = Request::get("/health")
            .header(header::CONTENT_LENGTH, BODY_LIMIT + 1)
            .body(Body::from(vec![0; BODY_LIMIT + 1]))
            .unwrap();

        let response = router().oneshot(request).await.unwrap();

        assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    }
}
