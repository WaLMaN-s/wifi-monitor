use crate::{
    db::rules,
    error::{AppError, AppResult},
    state::AppState,
};
use argon2::{
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use rand_core::OsRng;
use axum::{
    extract::{Request, State},
    http::{
        header::{AUTHORIZATION, COOKIE, SET_COOKIE},
        HeaderMap, HeaderValue, StatusCode,
    },
    middleware::Next,
    response::{IntoResponse, Response},
    Json,
};
use chrono::{Duration, Utc};
use jsonwebtoken::{decode, encode, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

const COOKIE_NAME: &str = "wifi_monitor_token";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    pub sub: String,
    pub exp: usize,
    pub iat: usize,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub username: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub current_password: String,
    pub new_password: String,
}

pub fn hash_password(plain: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    let argon2 = Argon2::default();
    let hash = argon2
        .hash_password(plain.as_bytes(), &salt)
        .map_err(|e| anyhow::anyhow!("Gagal hash password: {}", e))?;
    Ok(hash.to_string())
}

pub fn verify_password(plain: &str, hash_str: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash_str) else {
        return false;
    };
    Argon2::default()
        .verify_password(plain.as_bytes(), &parsed)
        .is_ok()
}

pub fn sign_jwt(username: &str, secret: &str) -> AppResult<String> {
    let now = Utc::now();
    let exp = (now + Duration::days(7)).timestamp() as usize;
    let claims = Claims {
        sub: username.to_string(),
        exp,
        iat: now.timestamp() as usize,
    };
    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(anyhow::anyhow!(e)))
}

pub fn verify_jwt(token: &str, secret: &str) -> Option<Claims> {
    decode::<Claims>(
        token,
        &DecodingKey::from_secret(secret.as_bytes()),
        &Validation::default(),
    )
    .ok()
    .map(|d| d.claims)
}

pub fn extract_token_from_headers(headers: &HeaderMap) -> Option<String> {
    if let Some(auth) = headers.get(AUTHORIZATION).and_then(|v| v.to_str().ok()) {
        if let Some(bearer) = auth.strip_prefix("Bearer ") {
            let trimmed = bearer.trim();
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
    }
    if let Some(cookie_hdr) = headers.get(COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let kv = part.trim();
            if let Some(val) = kv.strip_prefix(&format!("{}=", COOKIE_NAME)) {
                let trimmed = val.trim();
                if !trimmed.is_empty() {
                    return Some(trimmed.to_string());
                }
            }
        }
    }
    None
}

pub async fn require_auth(
    State(state): State<AppState>,
    mut req: Request,
    next: Next,
) -> Result<Response, AppError> {
    let token = extract_token_from_headers(req.headers())
        .ok_or_else(|| AppError::Unauthorized("Silakan login terlebih dahulu".to_string()))?;

    let claims = verify_jwt(&token, &state.config.jwt_secret)
        .ok_or_else(|| AppError::Unauthorized("Sesi tidak valid atau sudah kedaluwarsa".to_string()))?;

    req.extensions_mut().insert(claims);
    Ok(next.run(req).await)
}

pub async fn login(
    State(state): State<AppState>,
    Json(body): Json<LoginRequest>,
) -> AppResult<Response> {
    let username = body.username.trim();
    if username.is_empty() || body.password.is_empty() {
        return Err(AppError::BadRequest(
            "Username dan password wajib diisi".to_string(),
        ));
    }

    let user = rules::get_admin_by_username(&state.db, username)
        .await?
        .ok_or_else(|| AppError::Unauthorized("Username atau password salah".to_string()))?;

    if !verify_password(&body.password, &user.password_hash) {
        return Err(AppError::Unauthorized(
            "Username atau password salah".to_string(),
        ));
    }

    let token = sign_jwt(&user.username, &state.config.jwt_secret)?;
    let cookie_val = format!(
        "{}={}; HttpOnly; SameSite=Lax; Path=/; Max-Age=604800",
        COOKIE_NAME, token
    );

    let mut resp = (
        StatusCode::OK,
        Json(AuthResponse {
            token,
            username: user.username,
        }),
    )
        .into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().insert(SET_COOKIE, hv);
    }
    Ok(resp)
}

pub async fn logout() -> Response {
    let mut resp = (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response();
    if let Ok(hv) = HeaderValue::from_str(&format!(
        "{}=; HttpOnly; SameSite=Lax; Path=/; Max-Age=0",
        COOKIE_NAME
    )) {
        resp.headers_mut().insert(SET_COOKIE, hv);
    }
    resp
}

pub async fn me(axum::Extension(claims): axum::Extension<Claims>) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "username": claims.sub
    }))
}

pub async fn change_password(
    State(state): State<AppState>,
    axum::Extension(claims): axum::Extension<Claims>,
    Json(body): Json<ChangePasswordRequest>,
) -> AppResult<Json<serde_json::Value>> {
    if body.new_password.trim().len() < 8 {
        return Err(AppError::BadRequest(
            "Password baru minimal 8 karakter".to_string(),
        ));
    }

    let user = rules::get_admin_by_username(&state.db, &claims.sub)
        .await?
        .ok_or_else(|| AppError::NotFound("Akun admin tidak ditemukan".to_string()))?;

    if !verify_password(&body.current_password, &user.password_hash) {
        return Err(AppError::Unauthorized(
            "Password saat ini salah".to_string(),
        ));
    }

    let new_hash = hash_password(&body.new_password).map_err(AppError::Internal)?;
    rules::update_admin_password(&state.db, &claims.sub, &new_hash).await?;

    Ok(Json(serde_json::json!({ "ok": true })))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_password_and_jwt() {
        let hash = hash_password("supersecret123").unwrap();
        assert!(verify_password("supersecret123", &hash));
        assert!(!verify_password("wrong", &hash));

        let jwt = sign_jwt("admin", "test-secret-key").unwrap();
        let claims = verify_jwt(&jwt, "test-secret-key").unwrap();
        assert_eq!(claims.sub, "admin");
        assert!(verify_jwt(&jwt, "wrong-secret").is_none());
    }
}
