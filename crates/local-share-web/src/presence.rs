use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, HeaderValue};
use axum::middleware::Next;
use axum::response::Response;
use local_share_core::domain::{is_valid_visitor_id, new_visitor_id};

use crate::context::WebContext;

const VISITOR_COOKIE_NAME: &str = "local_share_visitor";
const VISITOR_COOKIE_MAX_AGE_SECONDS: u64 = 365 * 24 * 60 * 60;

/// Records the browser behind each request as an active website visitor.
///
/// A browser without a valid visitor cookie gets a new random id and a cookie,
/// so refreshes and page loads of the same browser count as one user.
pub async fn visitor_middleware(
    State(context): State<Arc<WebContext>>,
    request: Request,
    next: Next,
) -> Response {
    let existing = extract_visitor_id(request.headers());
    let id = existing.clone().unwrap_or_else(new_visitor_id);
    context.state.record_visitor(&id);

    let mut response = next.run(request).await;
    if existing.is_none() {
        if let Ok(value) = HeaderValue::from_str(&visitor_cookie(&id)) {
            response.headers_mut().append(header::SET_COOKIE, value);
        }
    }
    response
}

/// Read a well-formed visitor id from the cookie header.
fn extract_visitor_id(headers: &HeaderMap) -> Option<String> {
    let cookie_header = headers.get(header::COOKIE)?.to_str().ok()?;
    cookie_header.split(';').find_map(|part| {
        let value = part.trim().strip_prefix(VISITOR_COOKIE_NAME)?;
        let value = value.strip_prefix('=')?;
        is_valid_visitor_id(value).then(|| value.to_owned())
    })
}

fn visitor_cookie(id: &str) -> String {
    format!(
        "{name}={id}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}",
        name = VISITOR_COOKIE_NAME,
        max_age = VISITOR_COOKIE_MAX_AGE_SECONDS
    )
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    const VISITOR: &str = "0123456789abcdef0123456789abcdef";

    #[test]
    fn reads_a_valid_visitor_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_str(&format!("other=1; {VISITOR_COOKIE_NAME}={VISITOR}"))
                .expect("valid header"),
        );

        assert_eq!(extract_visitor_id(&headers), Some(VISITOR.to_owned()));
    }

    #[test]
    fn ignores_a_malformed_visitor_cookie() {
        let mut headers = HeaderMap::new();
        headers.insert(
            header::COOKIE,
            HeaderValue::from_static("local_share_visitor=not-a-visitor"),
        );

        assert_eq!(extract_visitor_id(&headers), None);
    }

    #[test]
    fn ignores_missing_cookie() {
        assert_eq!(extract_visitor_id(&HeaderMap::new()), None);
    }

    #[test]
    fn cookie_is_scoped_to_the_site_and_persistent() {
        let cookie = visitor_cookie(VISITOR);

        assert!(cookie.contains(&format!("{VISITOR_COOKIE_NAME}={VISITOR}")));
        assert!(cookie.contains("Path=/"));
        assert!(cookie.contains("SameSite=Lax"));
        assert!(cookie.contains("Max-Age=31536000"));
    }
}
