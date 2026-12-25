//! Crate tests for the centralised JWT module (`src/jwt.rs`).
//!
//! # Test index
//!
//! ## Session tokens
//!
//! - [`sign_and_verify_session_token`] — round-trip sign → verify.
//! - [`session_token_contains_expected_claims`] — `sub`, `iss`, `aud`,
//!   `role`, `username`, `gen`.
//! - [`session_token_admin_role`] — admin users get `role: "admin"`.
//! - [`session_token_has_kid_header`] — `kid` is present in the JWT
//!   header.
//! - [`session_token_rejected_with_email_verification_audience`] —
//!   audience mismatch → `TokenInvalid`.
//!
//! ## Email-verification tokens
//!
//! - [`sign_and_verify_email_verification_token`] — round-trip.
//! - [`email_token_contains_expected_claims`] — `sub`, `iss`, `aud`.
//! - [`email_token_rejected_with_session_audience`] — audience
//!   mismatch → `TokenInvalid`.
//!
//! ## Error paths
//!
//! - [`verify_rejects_garbage_token`] — random string → `TokenInvalid`.
//! - [`verify_rejects_tampered_token`] — flipped character →
//!   `TokenInvalid`.
//! - [`rsa09_keys_and_jwt11_tokens_remain_compatible`] — old keys and signed
//!   tokens still load and validate by expiry.

use std::sync::Arc;

use crate::config::Configuration;
use crate::errors::AuthError;
use crate::jwt::JsonWebToken;
use crate::models::user::UserCompact;

/// Build a `JsonWebToken` service using ephemeral auto-generated keys
/// (the default when no key paths are configured).
async fn jwt_service() -> JsonWebToken {
    let cfg = Arc::new(Configuration::for_tests());
    JsonWebToken::new(cfg).await
}

#[tokio::test]
async fn rsa09_keys_and_jwt11_tokens_remain_compatible() {
    // Test-only key pair; no deployment uses it. The pair and both tokens were
    // made before the upgrade, with rsa 0.9.10 and jsonwebtoken 11.1.0. One token
    // expires in 2100; the other expired in 2020.
    let cfg = Arc::new(Configuration::for_tests());
    {
        let mut settings = cfg.settings.write().await;
        settings.auth.private_key_pem = Some(include_str!("fixtures/test_only_rsa09_private.pem").to_owned());
        settings.auth.public_key_pem = Some(include_str!("fixtures/test_only_rsa09_public.pem").to_owned());
    }
    let jwt = JsonWebToken::new(cfg).await;
    let valid = include_str!("fixtures/test_only_jwt11_valid.txt").trim();
    let expired = include_str!("fixtures/test_only_jwt11_expired.txt").trim();
    let claims = jwt.verify(valid).expect("previous session token should verify");
    assert_eq!(claims.sub, 42);
    assert_eq!(claims.token_gen, 7);
    assert!(matches!(jwt.verify(expired), Err(AuthError::TokenExpired)));
    let new_token = jwt.sign(test_user(false), 0).await.unwrap();
    assert_eq!(jwt.verify(&new_token).unwrap().sub, 42);
}

fn test_user(is_admin: bool) -> UserCompact {
    UserCompact {
        user_id: 42,
        username: "testuser".to_string(),
        role: if is_admin {
            "admin".to_string()
        } else {
            "registered".to_string()
        },
    }
}

// ── Session tokens ───────────────────────────────────────────────────

#[tokio::test]
async fn sign_and_verify_session_token() {
    let jwt = jwt_service().await;
    let token = jwt.sign(test_user(false), 0).await.unwrap();
    let claims = jwt.verify(&token).unwrap();

    assert_eq!(claims.sub, 42);
    assert_eq!(claims.username, "testuser");
}

#[tokio::test]
async fn session_token_contains_expected_claims() {
    let jwt = jwt_service().await;
    let token = jwt.sign(test_user(false), 7).await.unwrap();
    let claims = jwt.verify(&token).unwrap();

    assert_eq!(claims.iss, "torrust-index");
    assert_eq!(claims.aud, "session");
    assert_eq!(claims.role, "registered");
    assert_eq!(claims.token_gen, 7);
    assert!(claims.iat > 0);
    assert!(claims.exp > claims.iat);
}

#[tokio::test]
async fn session_token_admin_role() {
    let jwt = jwt_service().await;
    let token = jwt.sign(test_user(true), 0).await.unwrap();
    let claims = jwt.verify(&token).unwrap();

    assert_eq!(claims.role, "admin");
}

#[tokio::test]
async fn session_token_has_kid_header() {
    let jwt = jwt_service().await;
    let token = jwt.sign(test_user(false), 0).await.unwrap();

    // Decode the header (first segment) without verification.
    let header = jsonwebtoken::decode_header(&token).unwrap();
    assert!(header.kid.is_some(), "JWT header should contain a `kid`");
    assert_eq!(header.alg, jsonwebtoken::Algorithm::RS256);
}

#[tokio::test]
async fn session_token_rejected_with_email_verification_audience() {
    let jwt = jwt_service().await;
    let token = jwt.sign(test_user(false), 0).await.unwrap();

    // Trying to verify a session token as an email-verification token
    // should fail because the audience does not match.
    let err = jwt.verify_email_token(&token).unwrap_err();
    assert_eq!(err, AuthError::TokenInvalid);
}

// ── Email-verification tokens ────────────────────────────────────────

#[tokio::test]
async fn sign_and_verify_email_verification_token() {
    let jwt = jwt_service().await;
    let token = jwt.sign_email_verification(99).await.unwrap();
    let claims = jwt.verify_email_token(&token).unwrap();

    assert_eq!(claims.sub, 99);
}

#[tokio::test]
async fn email_token_contains_expected_claims() {
    let jwt = jwt_service().await;
    let token = jwt.sign_email_verification(99).await.unwrap();
    let claims = jwt.verify_email_token(&token).unwrap();

    assert_eq!(claims.iss, "torrust-index");
    assert_eq!(claims.aud, "email-verification");
    assert!(claims.iat > 0);
    assert!(claims.exp > claims.iat);
}

#[tokio::test]
async fn email_token_rejected_with_session_audience() {
    let jwt = jwt_service().await;
    let token = jwt.sign_email_verification(99).await.unwrap();

    // Trying to verify an email-verification token as a session token
    // should fail because the audience does not match.
    let err = jwt.verify(&token).unwrap_err();
    assert_eq!(err, AuthError::TokenInvalid);
}

// ── Error paths ──────────────────────────────────────────────────────

#[tokio::test]
async fn verify_rejects_garbage_token() {
    let jwt = jwt_service().await;
    let err = jwt.verify("not-a-jwt").unwrap_err();
    assert_eq!(err, AuthError::TokenInvalid);
}

#[tokio::test]
async fn verify_rejects_tampered_token() {
    let jwt = jwt_service().await;
    let token = jwt.sign(test_user(false), 0).await.unwrap();

    // Flip a character in the signature (last segment).
    let mut chars: Vec<char> = token.chars().collect();
    let last = chars.len() - 1;
    chars[last] = if chars[last] == 'A' { 'B' } else { 'A' };
    let tampered: String = chars.into_iter().collect();

    let err = jwt.verify(&tampered).unwrap_err();
    assert_eq!(err, AuthError::TokenInvalid);
}
