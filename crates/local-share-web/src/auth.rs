use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    middleware::Next,
    response::Response,
};
use local_share_core::domain::{SessionClaims, SessionToken};

use crate::context::WebContext;

const SESSION_COOKIE_NAME: &str = "local_share_session";
const SESSION_TTL_SECONDS: u64 = 7 * 24 * 60 * 60; // 7 days

/// Extract session token from the cookie header.
fn extract_session_token(headers: &HeaderMap) -> Option<String> {
    let cookie_header = headers.get("cookie")?.to_str().ok()?;
    for part in cookie_header.split(';') {
        let part = part.trim();
        if let Some(value) = part.strip_prefix(&format!("{SESSION_COOKIE_NAME}=")) {
            return Some(value.to_owned());
        }
    }
    None
}

/// Paths that never require authentication.
fn is_public_path(path: &str) -> bool {
    matches!(
        path,
        "/login" | "/api/login" | "/logout" | "/assets/app.css" | "/assets/app.js" | "/api/texts"
    )
}

/// Axum middleware for session authentication.
pub async fn auth_middleware(
    State(context): State<Arc<WebContext>>,
    request: Request,
    next: Next,
) -> Response {
    if is_public_path(request.uri().path()) {
        return next.run(request).await;
    }

    let auth_config = context.auth.auth_config();

    // If no password is set, allow all access.
    if !auth_config.has_password() {
        return next.run(request).await;
    }

    // Extract and validate the session token.
    let fingerprint = auth_config.session_fingerprint();
    let token = extract_session_token(request.headers());
    let valid = token
        .as_deref()
        .and_then(|t| SessionToken::decode(t, &auth_config.session_secret).ok())
        .map(|claims| claims.is_valid() && claims.secret_version == fingerprint)
        .unwrap_or(false);

    if valid {
        return next.run(request).await;
    }

    // Unauthenticated: redirect browsers to the login page, reject API calls.
    let path = request.uri().path().to_owned();
    let accept = request
        .headers()
        .get("accept")
        .and_then(|h| h.to_str().ok());
    let wants_html = accept.map(|a| a.contains("text/html")).unwrap_or(false);

    if wants_html || path == "/" || path.starts_with("/browse") {
        return redirect_to_login(&path);
    }
    unauthorized_response()
}

fn redirect_to_login(original_path: &str) -> Response {
    let login_url = if original_path == "/" || original_path.is_empty() {
        "/login".to_owned()
    } else {
        format!("/login?redirect={}", urlencoding::encode(original_path))
    };
    let mut response = Response::new(axum::body::Body::empty());
    *response.status_mut() = StatusCode::FOUND;
    response
        .headers_mut()
        .insert("location", HeaderValue::from_str(&login_url).unwrap());
    response
}

fn unauthorized_response() -> Response {
    let mut response = Response::new(axum::body::Body::from("Unauthorized"));
    *response.status_mut() = StatusCode::UNAUTHORIZED;
    response.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    response
}

/// Login page handler.
pub async fn login_page(State(context): State<Arc<WebContext>>) -> Response {
    if !context.auth.auth_config().has_password() {
        return redirect_to_home();
    }
    static_response("text/html; charset=utf-8", LOGIN_HTML)
}

/// Login API handler. Accepts an `application/x-www-form-urlencoded` body.
pub async fn login_api(
    State(context): State<Arc<WebContext>>,
    body: axum::body::Bytes,
) -> Response {
    let auth_config = context.auth.auth_config();
    if !auth_config.has_password() {
        return redirect_to_home();
    }

    let form = match parse_form(&body) {
        Some(form) => form,
        None => return login_error_response("Invalid request"),
    };

    let password = form
        .iter()
        .find(|(key, _)| key == "password")
        .map(|(_, value)| value.as_str())
        .unwrap_or("");
    let redirect = form
        .iter()
        .find(|(key, _)| key == "redirect")
        .map(|(_, value)| value.clone())
        .filter(|value| value.starts_with('/') && !value.starts_with("//"))
        .unwrap_or_else(|| "/".to_owned());

    let verified = auth_config.verify_password(password).unwrap_or(false);
    if !verified {
        return login_error_response("Invalid password");
    }

    let claims = SessionClaims::new(auth_config.session_fingerprint(), SESSION_TTL_SECONDS);
    let token = match SessionToken::encode(&claims, &auth_config.session_secret) {
        Ok(token) => token,
        Err(_) => return login_error_response("Internal error"),
    };

    let mut response = Response::new(axum::body::Body::empty());
    *response.status_mut() = StatusCode::FOUND;
    response
        .headers_mut()
        .insert("location", HeaderValue::from_str(&redirect).unwrap());
    set_session_cookie(&mut response, &token);
    response
}

/// Logout handler.
pub async fn logout() -> Response {
    let mut response = Response::new(axum::body::Body::empty());
    *response.status_mut() = StatusCode::FOUND;
    response
        .headers_mut()
        .insert("location", HeaderValue::from_static("/login"));
    clear_session_cookie(&mut response);
    response
}

fn parse_form(body: &[u8]) -> Option<Vec<(String, String)>> {
    let text = std::str::from_utf8(body).ok()?;
    let mut fields = Vec::new();
    for pair in text.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let key = urlencoding::decode(key).ok()?.into_owned();
        let value = urlencoding::decode(value).ok()?.into_owned();
        fields.push((key, value));
    }
    Some(fields)
}

fn login_error_response(message: &str) -> Response {
    let body = format!(r#"{{"error": "{}"}}"#, message.replace('"', "\\\""));
    let mut response = Response::new(axum::body::Body::from(body));
    *response.status_mut() = StatusCode::UNAUTHORIZED;
    response.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    response
}

fn redirect_to_home() -> Response {
    let mut response = Response::new(axum::body::Body::empty());
    *response.status_mut() = StatusCode::FOUND;
    response
        .headers_mut()
        .insert("location", HeaderValue::from_static("/"));
    response
}

fn set_session_cookie(response: &mut Response, token: &str) {
    let cookie = format!(
        "{name}={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={max_age}",
        name = SESSION_COOKIE_NAME,
        max_age = SESSION_TTL_SECONDS
    );
    response
        .headers_mut()
        .insert("set-cookie", HeaderValue::from_str(&cookie).unwrap());
}

fn clear_session_cookie(response: &mut Response) {
    let cookie = format!(
        "{name}=; Path=/; HttpOnly; SameSite=Lax; Max-Age=0",
        name = SESSION_COOKIE_NAME
    );
    response
        .headers_mut()
        .insert("set-cookie", HeaderValue::from_str(&cookie).unwrap());
}

fn static_response(content_type: &'static str, body: &'static str) -> Response {
    let mut response = Response::new(axum::body::Body::from(body));
    response.headers_mut().insert(
        axum::http::header::CONTENT_TYPE,
        HeaderValue::from_static(content_type),
    );
    response
}

const LOGIN_HTML: &str = r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Local Share - Login</title>
<link rel="stylesheet" href="/assets/app.css">
<style>
.login-container { max-width: 400px; margin: 60px auto; padding: 24px; background: #fff; border: 1px solid #d1d5db; border-radius: 8px; box-shadow: 0 1px 3px rgba(0,0,0,0.1); }
.login-container h1 { margin: 0 0 24px; font-size: 1.5rem; }
.login-form { display: flex; flex-direction: column; gap: 16px; }
.login-form label { display: flex; flex-direction: column; gap: 6px; font-size: 0.95rem; }
.login-form input[type="password"] { padding: 10px 12px; border: 1px solid #d1d5db; border-radius: 6px; font: inherit; }
.login-form button { padding: 12px; background: #1d4ed8; color: #fff; border: none; border-radius: 6px; font: inherit; font-size: 1rem; cursor: pointer; }
.login-form button:hover { background: #1e40af; }
.login-error { color: #dc2626; font-size: 0.9rem; min-height: 1.2em; }
@media (prefers-color-scheme: dark) {
    .login-container { background: #1f2937; border-color: #374151; }
    .login-form input[type="password"] { background: #374151; border-color: #4b5563; color: #f9fafb; }
    .login-form button { background: #3b82f6; }
    .login-form button:hover { background: #2563eb; }
}
</style>
</head>
<body>
<div class="login-container">
<h1>Local Share</h1>
<form class="login-form" id="login-form">
<label>Password<input type="password" name="password" autocomplete="current-password" required autofocus></label>
<div class="login-error" id="error" aria-live="polite"></div>
<button type="submit">Sign in</button>
</form>
</div>
<script>
document.getElementById('login-form').addEventListener('submit', async (e) => {
    e.preventDefault();
    const form = e.target;
    const errorEl = document.getElementById('error');
    const submitBtn = form.querySelector('button');
    const formData = new FormData(form);
    const params = new URLSearchParams();
    const redirect = new URLSearchParams(window.location.search).get('redirect') || '/';
    params.append('password', formData.get('password'));
    params.append('redirect', redirect);
    submitBtn.disabled = true;
    submitBtn.textContent = 'Signing in...';
    errorEl.textContent = '';
    try {
        const res = await fetch('/api/login', {
            method: 'POST',
            headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
            body: params.toString()
        });
        if (res.ok) {
            window.location.href = redirect;
        } else {
            const data = await res.json().catch(() => ({}));
            errorEl.textContent = data.error || 'Login failed';
        }
    } catch {
        errorEl.textContent = 'Network error';
    } finally {
        submitBtn.disabled = false;
        submitBtn.textContent = 'Sign in';
    }
});
</script>
</body>
</html>
"#;
