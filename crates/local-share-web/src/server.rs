use std::io::SeekFrom;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header::{
    ACCEPT_RANGES, CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_RANGE,
    CONTENT_SECURITY_POLICY, CONTENT_TYPE, RANGE, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::middleware;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use local_share_core::domain::ServerConfig;
use local_share_core::error::ShareError;
use local_share_core::i18n::Translator;
use local_share_core::ports::{AuthPort, ServerPort, SharedEntryRepository};
use local_share_core::AppState;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::oneshot;
use tokio_util::io::ReaderStream;

use crate::auth::{auth_middleware, login_api, login_page, logout};
use crate::context::WebContext;
use crate::encoding::encode_path;
use crate::presence::visitor_middleware;
use crate::routes::{self, Page};

const INDEX_HTML: &str = include_str!("../static/index.html");
const APP_CSS: &str = include_str!("../static/app.css");
const APP_JS: &str = include_str!("../static/app.js");

/// HTTP server for Local Share.
pub struct WebServer {
    context: Arc<WebContext>,
    running: Mutex<Option<RunningServer>>,
}

struct RunningServer {
    shutdown: oneshot::Sender<()>,
    thread: JoinHandle<()>,
}

impl WebServer {
    /// Create a server that reads entries from `entries`.
    pub fn new(
        entries: Arc<dyn SharedEntryRepository>,
        translator: Arc<Translator>,
        auth_port: Arc<dyn AuthPort>,
        state: Arc<AppState>,
    ) -> Self {
        Self {
            context: Arc::new(WebContext::new(entries, translator, auth_port, state)),
            running: Mutex::new(None),
        }
    }
}

impl ServerPort for WebServer {
    fn start(&self, config: ServerConfig, address: IpAddr) -> Result<(), ShareError> {
        let mut running = self
            .running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if running.is_some() {
            return Err(ShareError::ServerRunning);
        }

        let socket = SocketAddr::new(address, config.port);
        let listener = std::net::TcpListener::bind(socket).map_err(|error| {
            if error.kind() == std::io::ErrorKind::AddrInUse {
                ShareError::PortInUse { port: config.port }
            } else {
                ShareError::Io {
                    detail: format!("could not bind {socket}: {error}"),
                }
            }
        })?;
        listener
            .set_nonblocking(true)
            .map_err(|error| ShareError::Io {
                detail: format!("could not configure listener: {error}"),
            })?;

        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| ShareError::Io {
                detail: format!("could not build server runtime: {error}"),
            })?;

        let (shutdown, shutdown_signal) = oneshot::channel();
        let router = build_router(Arc::clone(&self.context));
        let thread = std::thread::Builder::new()
            .name("local-share-web".to_owned())
            .spawn(move || {
                runtime.block_on(async move {
                    let listener = match tokio::net::TcpListener::from_std(listener) {
                        Ok(listener) => listener,
                        Err(error) => {
                            tracing::error!(error = %error, "could not start HTTP listener");
                            return;
                        }
                    };

                    let result = axum::serve(listener, router)
                        .with_graceful_shutdown(async move {
                            let _ = shutdown_signal.await;
                        })
                        .await;
                    if let Err(error) = result {
                        tracing::error!(error = %error, "HTTP server stopped with an error");
                    }
                });
            })
            .map_err(|error| ShareError::Io {
                detail: format!("could not spawn server thread: {error}"),
            })?;

        *running = Some(RunningServer { shutdown, thread });
        Ok(())
    }

    fn stop(&self) -> Result<(), ShareError> {
        let running = self
            .running
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .take();

        let Some(running) = running else {
            return Ok(());
        };

        let _ = running.shutdown.send(());
        running.thread.join().map_err(|_| ShareError::Internal {
            detail: "server thread panicked".to_owned(),
        })
    }
}

fn build_router(context: Arc<WebContext>) -> Router {
    Router::new()
        // Public routes (no auth required).
        .route("/login", get(login_page))
        .route("/api/login", post(login_api))
        .route("/logout", get(logout))
        .route("/assets/app.css", get(stylesheet))
        .route("/assets/app.js", get(script))
        .route("/api/texts", get(texts_json))
        // Protected routes (require auth).
        .route("/", get(index))
        .route("/browse/{*path}", get(index))
        .route("/api/entries", get(entries_json))
        .route("/api/browse/{*path}", get(browse_json))
        .route("/files/{*path}", get(download))
        .route("/preview/{*path}", get(preview))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&context),
            auth_middleware,
        ))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(4096))
        .layer(middleware::from_fn_with_state(
            Arc::clone(&context),
            visitor_middleware,
        ))
        .with_state(context)
}

async fn index() -> Response {
    static_response("text/html; charset=utf-8", INDEX_HTML)
}

async fn stylesheet() -> Response {
    static_response("text/css; charset=utf-8", APP_CSS)
}

async fn script() -> Response {
    static_response("text/javascript; charset=utf-8", APP_JS)
}

fn static_response(content_type: &'static str, body: &'static str) -> Response {
    let mut response = Response::new(Body::from(body));
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    response
}

async fn texts_json(State(context): State<Arc<WebContext>>) -> Response {
    page_response(routes::texts_json(&context))
}

async fn entries_json(State(context): State<Arc<WebContext>>) -> Response {
    let task_context = Arc::clone(&context);
    match tokio::task::spawn_blocking(move || routes::entries_json(&task_context)).await {
        Ok(page) => page_response(page),
        Err(error) => internal_error(&context, error.to_string()),
    }
}

async fn browse_json(State(context): State<Arc<WebContext>>, Path(path): Path<String>) -> Response {
    let task_context = Arc::clone(&context);
    let result =
        tokio::task::spawn_blocking(move || routes::browse_json(&task_context, &path)).await;
    match result {
        Ok(Ok(page)) => page_response(page),
        Ok(Err(error)) => api_error_response(&context, &error),
        Err(error) => internal_error(&context, error.to_string()),
    }
}

async fn download(
    State(context): State<Arc<WebContext>>,
    Path(path): Path<String>,
    headers: HeaderMap,
) -> Response {
    let task_context = Arc::clone(&context);
    let result = tokio::task::spawn_blocking(move || routes::download(&task_context, &path)).await;
    let download = match result {
        Ok(Ok(download)) => download,
        Ok(Err(error)) => return download_error_response(&context, &error),
        Err(error) => return internal_error(&context, error.to_string()),
    };

    let (status, start, end) = match select_range(headers.get(RANGE), download.size) {
        Ok(range) => range,
        Err(response) => return response,
    };
    let length = range_length(download.size, start, end);

    let mut file = tokio::fs::File::from_std(download.file);
    if start > 0 {
        if let Err(error) = file.seek(SeekFrom::Start(start)).await {
            return internal_error(&context, error.to_string());
        }
    }

    let body = Body::from_stream(ReaderStream::new(file.take(length)));
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    response
        .headers_mut()
        .insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if status == StatusCode::PARTIAL_CONTENT {
        if let Ok(value) = HeaderValue::from_str(&format!("bytes {start}-{end}/{}", download.size))
        {
            response.headers_mut().insert(CONTENT_RANGE, value);
        }
    }
    if let Ok(value) = HeaderValue::from_str(&length.to_string()) {
        response.headers_mut().insert(CONTENT_LENGTH, value);
    }
    if let Ok(disposition) =
        HeaderValue::from_str(&content_disposition("attachment", &download.name))
    {
        response
            .headers_mut()
            .insert(CONTENT_DISPOSITION, disposition);
    }
    response
}

async fn preview(
    State(context): State<Arc<WebContext>>,
    Path(path): Path<String>,
    headers: HeaderMap,
) -> Response {
    let task_context = Arc::clone(&context);
    let result = tokio::task::spawn_blocking(move || routes::preview(&task_context, &path)).await;
    let preview = match result {
        Ok(Ok(preview)) => preview,
        Ok(Err(error)) => return download_error_response(&context, &error),
        Err(error) => return internal_error(&context, error.to_string()),
    };

    let requested = select_range(headers.get(RANGE), preview.size);
    let (status, start, end) = match requested {
        Ok(range) => range,
        Err(response) => return response,
    };
    let length = range_length(preview.size, start, end);

    let mut file = tokio::fs::File::from_std(preview.file);
    if start > 0 {
        if let Err(error) = file.seek(SeekFrom::Start(start)).await {
            return internal_error(&context, error.to_string());
        }
    }

    let body = Body::from_stream(ReaderStream::new(file.take(length)));
    let mut response = Response::new(body);
    *response.status_mut() = status;
    response
        .headers_mut()
        .insert(CONTENT_TYPE, HeaderValue::from_static(preview.content_type));
    response
        .headers_mut()
        .insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    response.headers_mut().insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("sandbox allow-same-origin"),
    );
    response
        .headers_mut()
        .insert(CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
        .headers_mut()
        .insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if status == StatusCode::PARTIAL_CONTENT {
        if let Ok(value) = HeaderValue::from_str(&format!("bytes {start}-{end}/{}", preview.size)) {
            response.headers_mut().insert(CONTENT_RANGE, value);
        }
    }
    if let Ok(value) = HeaderValue::from_str(&length.to_string()) {
        response.headers_mut().insert(CONTENT_LENGTH, value);
    }
    if let Ok(disposition) = HeaderValue::from_str(&content_disposition("inline", &preview.name)) {
        response
            .headers_mut()
            .insert(CONTENT_DISPOSITION, disposition);
    }
    response
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ByteRange {
    Partial { start: u64, end: u64 },
    Unsatisfiable,
}

fn parse_range(value: &str, size: u64) -> Option<ByteRange> {
    let value = value.strip_prefix("bytes=")?;
    if value.contains(',') {
        return None;
    }
    let (start, end) = value.split_once('-')?;
    let start = start.trim();
    let end = end.trim();

    if start.is_empty() {
        let suffix = end.parse::<u64>().ok()?;
        if suffix == 0 || size == 0 {
            return Some(ByteRange::Unsatisfiable);
        }
        return Some(ByteRange::Partial {
            start: size.saturating_sub(suffix),
            end: size - 1,
        });
    }

    let start = start.parse::<u64>().ok()?;
    let end = if end.is_empty() {
        size.saturating_sub(1)
    } else {
        end.parse::<u64>().ok()?.min(size.saturating_sub(1))
    };
    if size == 0 || start >= size || start > end {
        return Some(ByteRange::Unsatisfiable);
    }
    Some(ByteRange::Partial { start, end })
}

/// Resolve the requested byte range against the file size.
///
/// Returns the response status and the inclusive `start`/`end` offsets to serve.
/// An unsatisfiable range becomes a ready `416` response.
fn select_range(
    range: Option<&HeaderValue>,
    size: u64,
) -> Result<(StatusCode, u64, u64), Response> {
    let requested = range
        .and_then(|value| value.to_str().ok())
        .and_then(|value| parse_range(value, size));
    match requested {
        Some(ByteRange::Unsatisfiable) => Err(unsatisfiable_range(size)),
        Some(ByteRange::Partial { start, end }) => Ok((StatusCode::PARTIAL_CONTENT, start, end)),
        None => Ok((StatusCode::OK, 0, size.saturating_sub(1))),
    }
}

/// Number of bytes in an inclusive range, or zero for an empty file.
fn range_length(size: u64, start: u64, end: u64) -> u64 {
    if size == 0 {
        0
    } else {
        end - start + 1
    }
}

fn unsatisfiable_range(size: u64) -> Response {
    let mut response = Response::new(Body::empty());
    *response.status_mut() = StatusCode::RANGE_NOT_SATISFIABLE;
    response
        .headers_mut()
        .insert(ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    if let Ok(value) = HeaderValue::from_str(&format!("bytes */{size}")) {
        response.headers_mut().insert(CONTENT_RANGE, value);
    }
    response
}

fn page_response(page: Page) -> Response {
    (page.status, [(CONTENT_TYPE, page.content_type)], page.body).into_response()
}

fn api_error_response(context: &WebContext, error: &ShareError) -> Response {
    log_error(error);
    page_response(routes::error_json(context, error))
}

fn download_error_response(context: &WebContext, error: &ShareError) -> Response {
    log_error(error);
    let mut response = Response::new(Body::from(context.translator.translate(error.text_key())));
    *response.status_mut() = routes::status_for(error);
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

fn internal_error(context: &WebContext, detail: String) -> Response {
    api_error_response(context, &ShareError::Internal { detail })
}

fn log_error(error: &ShareError) {
    if error.is_internal() {
        tracing::error!(error = %error, "request failed");
    } else {
        tracing::warn!(error = %error, "request rejected");
    }
}

fn content_disposition(disposition: &str, name: &str) -> String {
    let fallback = name
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_' | ' ') {
                character
            } else {
                '_'
            }
        })
        .collect::<String>();
    let encoded = encode_path(std::path::Path::new(name));
    format!("{disposition}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_content_disposition() {
        let value = content_disposition("attachment", "a\"b\n.txt");
        assert!(!value.contains('\n'));
        assert!(value.contains("filename=\"a_b_.txt\""));
    }

    #[test]
    fn selects_partial_ranges_for_downloads() {
        let partial = HeaderValue::from_static("bytes=10-19");
        let Ok(range) = select_range(Some(&partial), 100) else {
            panic!("range should be satisfiable");
        };
        assert_eq!(range, (StatusCode::PARTIAL_CONTENT, 10, 19));
        assert_eq!(range_length(100, 10, 19), 10);

        let Ok(full) = select_range(None, 100) else {
            panic!("missing range should serve the whole file");
        };
        assert_eq!(full, (StatusCode::OK, 0, 99));

        let Ok(empty) = select_range(None, 0) else {
            panic!("empty file should still respond");
        };
        assert_eq!(empty, (StatusCode::OK, 0, 0));
        assert_eq!(range_length(0, 0, 0), 0);

        let unsatisfiable = HeaderValue::from_static("bytes=200-");
        assert!(select_range(Some(&unsatisfiable), 100).is_err());
    }

    #[test]
    fn parses_byte_ranges() {
        assert_eq!(
            parse_range("bytes=0-9", 100),
            Some(ByteRange::Partial { start: 0, end: 9 })
        );
        assert_eq!(
            parse_range("bytes=90-", 100),
            Some(ByteRange::Partial { start: 90, end: 99 })
        );
        assert_eq!(
            parse_range("bytes=-10", 100),
            Some(ByteRange::Partial { start: 90, end: 99 })
        );
        assert_eq!(
            parse_range("bytes=90-500", 100),
            Some(ByteRange::Partial { start: 90, end: 99 })
        );
        assert_eq!(
            parse_range("bytes=200-", 100),
            Some(ByteRange::Unsatisfiable)
        );
        assert_eq!(parse_range("bytes=0-1,4-5", 100), None);
        assert_eq!(parse_range("items=0-1", 100), None);
    }
}
