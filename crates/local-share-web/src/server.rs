use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_TYPE};
use axum::http::HeaderValue;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use local_share_core::domain::ServerConfig;
use local_share_core::error::ShareError;
use local_share_core::i18n::Translator;
use local_share_core::ports::{ServerPort, SharedEntryRepository};
use tokio::sync::oneshot;
use tokio_util::io::ReaderStream;

use crate::context::WebContext;
use crate::encoding::encode_path;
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
    pub fn new(entries: Arc<dyn SharedEntryRepository>, translator: Arc<Translator>) -> Self {
        Self {
            context: Arc::new(WebContext::new(entries, translator)),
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
        .route("/", get(index))
        .route("/browse/{*path}", get(index))
        .route("/assets/app.css", get(stylesheet))
        .route("/assets/app.js", get(script))
        .route("/api/texts", get(texts_json))
        .route("/api/entries", get(entries_json))
        .route("/api/browse/{*path}", get(browse_json))
        .route("/files/{*path}", get(download))
        .layer(tower_http::limit::RequestBodyLimitLayer::new(1024))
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

async fn download(State(context): State<Arc<WebContext>>, Path(path): Path<String>) -> Response {
    let task_context = Arc::clone(&context);
    let result = tokio::task::spawn_blocking(move || routes::download(&task_context, &path)).await;
    let download = match result {
        Ok(Ok(download)) => download,
        Ok(Err(error)) => return download_error_response(&context, &error),
        Err(error) => return internal_error(&context, error.to_string()),
    };

    let file = tokio::fs::File::from_std(download.file);
    let body = Body::from_stream(ReaderStream::new(file));
    let mut response = Response::new(body);
    response.headers_mut().insert(
        CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    if let Ok(length) = HeaderValue::from_str(&download.size.to_string()) {
        response.headers_mut().insert(CONTENT_LENGTH, length);
    }
    if let Ok(disposition) = HeaderValue::from_str(&content_disposition(&download.name)) {
        response
            .headers_mut()
            .insert(CONTENT_DISPOSITION, disposition);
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

fn content_disposition(name: &str) -> String {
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
    format!("attachment; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitizes_content_disposition() {
        let value = content_disposition("a\"b\n.txt");
        assert!(!value.contains('\n'));
        assert!(value.contains("filename=\"a_b_.txt\""));
    }
}
