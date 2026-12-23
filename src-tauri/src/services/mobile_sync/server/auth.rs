use axum::Json;
use axum::extract::{ConnectInfo, Request, State};
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::services::mobile_sync;

use super::helpers::{
    Attempt, LOCKOUT_MAX_SECS, LOCKOUT_SECS, MAX_ATTEMPT_ENTRIES, MAX_PAIR_FAILURES,
    MAX_PAIR_FAILURES_GLOBAL, PairBody, PairResponse, SharedState, now_secs, secret_eq,
};

const GLOBAL_PAIR_WINDOW_SECS: u64 = 15 * 60;

fn is_lan_ip(ip: std::net::IpAddr) -> bool {
    use std::net::IpAddr;
    match ip {
        IpAddr::V4(v4) => v4.is_loopback() || v4.is_private() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}

fn lan_request(req: &Request) -> bool {
    req.extensions()
        .get::<ConnectInfo<std::net::SocketAddr>>()
        .map(|c| is_lan_ip(c.0.ip()))
        .unwrap_or(false)
}

async fn pair_global_allowed(state: &SharedState) -> bool {
    let mut global = state.global_pair_failures.lock().await;
    if global.1 >= MAX_PAIR_FAILURES_GLOBAL
        && now_secs().saturating_sub(global.0) >= GLOBAL_PAIR_WINDOW_SECS
    {
        *global = (0, 0);
    }
    global.1 < MAX_PAIR_FAILURES_GLOBAL
}

async fn record_global_failure(state: &SharedState) {
    let mut global = state.global_pair_failures.lock().await;
    let now = now_secs();
    if now.saturating_sub(global.0) >= GLOBAL_PAIR_WINDOW_SECS {
        *global = (now, 0);
    }
    global.0 = now;
    global.1 = global.1.saturating_add(1);
}

async fn clear_global_failures(state: &SharedState) {
    *state.global_pair_failures.lock().await = (0, 0);
}

pub(super) async fn auth_middleware(
    State(state): State<SharedState>,
    req: Request,
    next: Next,
) -> Response {
    if !lan_request(&req) {
        return (StatusCode::FORBIDDEN, "forbidden").into_response();
    }
    let path = req.uri().path();
    if path == "/pair" || path == "/health" {
        return next.run(req).await;
    }

    let expected = state.token.lock().await.clone();
    let authorized = req
        .headers()
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .is_some_and(|t| !expected.is_empty() && secret_eq(t, &expected));

    if authorized {
        next.run(req).await
    } else {
        (StatusCode::UNAUTHORIZED, "unauthorized").into_response()
    }
}

pub(super) async fn pair(
    State(state): State<SharedState>,
    ConnectInfo(addr): ConnectInfo<std::net::SocketAddr>,
    Json(body): Json<PairBody>,
) -> Result<Json<PairResponse>, (StatusCode, &'static str)> {
    let key = addr.ip().to_string();

    if !pair_global_allowed(&state).await {
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many attempts"));
    }

    if lockout_for(&state, &key).await {
        return Err((StatusCode::TOO_MANY_REQUESTS, "too many attempts"));
    }

    let pin = state.pin.lock().await.clone();
    if !secret_eq(body.pin.trim(), &pin) {
        record_failure(&state, &key).await;
        record_global_failure(&state).await;
        return Err((StatusCode::FORBIDDEN, "wrong pin"));
    }

    clear_attempts(&state, &key).await;
    clear_global_failures(&state).await;

    let token = state.token.lock().await.clone();
    let cfg = mobile_sync::load_config(&state.user_data);
    Ok(Json(PairResponse {
        token,
        port: cfg.port,
    }))
}

async fn lockout_for(state: &SharedState, key: &str) -> bool {
    let mut attempts = state.attempts.lock().await;
    let Some(entry) = attempts.get_mut(key) else {
        return false;
    };
    match entry.locked_until {
        Some(until) if until > now_secs() => true,
        Some(_) => {
            entry.locked_until = None;
            false
        }
        None => false,
    }
}

async fn record_failure(state: &SharedState, key: &str) {
    let mut attempts = state.attempts.lock().await;
    if attempts.len() >= MAX_ATTEMPT_ENTRIES && !attempts.contains_key(key) {
        let now = now_secs();
        attempts.retain(|_, entry| entry.locked_until.is_some_and(|until| until > now));
        if attempts.len() >= MAX_ATTEMPT_ENTRIES {
            return;
        }
    }
    let entry = attempts.entry(key.to_string()).or_insert(Attempt {
        failures: 0,
        locked_until: None,
        lockouts: 0,
    });
    entry.failures += 1;
    if entry.failures < MAX_PAIR_FAILURES {
        return;
    }
    entry.failures = 0;
    entry.lockouts = entry.lockouts.saturating_add(1);
    let shift = entry.lockouts.min(6) - 1;
    let secs = LOCKOUT_SECS
        .saturating_mul(1u64 << shift)
        .min(LOCKOUT_MAX_SECS);
    entry.locked_until = Some(now_secs() + secs);
}

async fn clear_attempts(state: &SharedState, key: &str) {
    state.attempts.lock().await.remove(key);
}
