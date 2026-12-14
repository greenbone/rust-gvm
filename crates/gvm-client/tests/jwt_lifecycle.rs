// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG
#![allow(missing_docs, clippy::unwrap_used)]
#![cfg(feature = "unix-socket-tests")]
use gvm_client::{CommandSupport, GmpClient, WireTraceEvent};
use gvm_connection::UnixSocketConnection;
use gvm_gmp::commands::authentication::{AuthenticateRequest, LogoutRequest, RefreshTokenRequest};
use gvm_gmp::responses::AuthenticateResponse;
use gvm_mock_server::{GmpVersion, MockGmpServer, ResourceStore, ServerMode};
use std::sync::{Arc, Mutex};

async fn setup() -> (MockGmpServer, ResourceStore) {
    let slot = Arc::new(Mutex::new(None));
    let save = slot.clone();
    let server = MockGmpServer::builder()
        .mode(ServerMode::Stateful)
        .version(GmpVersion::V22_7)
        .credentials("admin", "secret")
        .seed(move |store| *save.lock().unwrap() = Some(store.clone()))
        .unix_socket_auto()
        .build()
        .await
        .unwrap();
    let store = slot.lock().unwrap().take().unwrap();
    (server, store)
}
async fn connect(server: &MockGmpServer) -> GmpClient<UnixSocketConnection> {
    GmpClient::connect(UnixSocketConnection::with_path(
        server.socket_path().unwrap(),
    ))
    .await
    .unwrap()
}
async fn issue(client: &mut GmpClient<UnixSocketConnection>) -> AuthenticateResponse {
    let mut request = AuthenticateRequest::new("admin", "secret");
    request.request_token = Some(true);
    client.authenticate(request).await.unwrap()
}
fn rotate(pair: &AuthenticateResponse) -> RefreshTokenRequest {
    RefreshTokenRequest::new(
        pair.token.clone().unwrap(),
        pair.refresh_token.clone().unwrap(),
    )
}
fn revoke(pair: &AuthenticateResponse) -> LogoutRequest {
    LogoutRequest::with_tokens(
        pair.token.clone().unwrap(),
        pair.refresh_token.clone().unwrap(),
    )
}

#[tokio::test]
async fn preauth_expired_access_rotation_replay_and_connection_states() {
    let (server, store) = setup().await;
    let mut issuer = connect(&server).await;
    let pair = issue(&mut issuer).await;
    issuer.discover_commands().await.unwrap();
    assert_eq!(
        issuer.command_support("refresh_token"),
        CommandSupport::Supported
    );
    server.clear_history();
    issuer.disconnect().await.unwrap();
    let mut client = connect(&server).await;
    assert_eq!(
        client.command_support("refresh_token"),
        CommandSupport::AvailabilityUnknown
    );
    store.advance_token_clock(60);
    assert!(client
        .authenticate(AuthenticateRequest::with_token(pair.token.clone().unwrap()))
        .await
        .is_err());
    let replacement = client.refresh_token(rotate(&pair)).await.unwrap();
    assert!(
        client.logout(LogoutRequest::new()).await.is_err(),
        "refresh must not authenticate"
    );
    assert_ne!(replacement.token, pair.token);
    assert_ne!(replacement.refresh_token, pair.refresh_token);
    assert!(replacement.refresh_token_expiration_time > pair.refresh_token_expiration_time);
    client
        .authenticate(AuthenticateRequest::with_token(
            replacement.token.clone().unwrap(),
        ))
        .await
        .unwrap();
    let next = client.refresh_token(rotate(&replacement)).await.unwrap();
    assert_eq!(
        server.authenticated_session_count(),
        1,
        "refresh preserves authenticated state"
    );
    assert!(
        client.refresh_token(rotate(&pair)).await.is_err(),
        "replay fails"
    );
    assert!(
        client.refresh_token(rotate(&next)).await.is_err(),
        "replay revokes descendants"
    );
    client.logout(LogoutRequest::new()).await.unwrap();
    // Revocation does not invalidate already-issued, unexpired access JWTs.
    client
        .authenticate(AuthenticateRequest::with_token(next.token.unwrap()))
        .await
        .unwrap();
    assert!(!server
        .command_history()
        .iter()
        .any(|entry| entry.command_name() == "help"));
    server.shutdown().await;
}

#[tokio::test]
async fn logout_isolation_expiry_and_failure_state() {
    let (server, store) = setup().await;
    let mut client = connect(&server).await;
    let first = issue(&mut client).await;
    client.logout(LogoutRequest::new()).await.unwrap();
    let other = issue(&mut client).await;
    assert!(client
        .logout(LogoutRequest::with_tokens("invalid", "invalid"))
        .await
        .is_err());
    assert_eq!(server.authenticated_session_count(), 1);
    store.advance_token_clock(61);
    client.logout(revoke(&first)).await.unwrap();
    assert_eq!(server.authenticated_session_count(), 0);
    client.logout(revoke(&first)).await.unwrap(); // retained history is idempotent
    assert!(client.refresh_token(rotate(&first)).await.is_err());
    let other_rotated = client.refresh_token(rotate(&other)).await.unwrap();
    // Consumed history can identify the session for pre-auth logout.
    client.logout(revoke(&other)).await.unwrap();
    assert!(client.refresh_token(rotate(&other_rotated)).await.is_err());
    let expiring = issue(&mut client).await;
    client.logout(LogoutRequest::new()).await.unwrap();
    store.advance_token_clock(900);
    assert!(client.refresh_token(rotate(&expiring)).await.is_err());
    client.logout(revoke(&expiring)).await.unwrap(); // expired retained history
    server.shutdown().await;
}

#[tokio::test]
async fn lifecycle_wire_trace_redacts_both_tokens() {
    let (server, _) = setup().await;
    let events = Arc::new(Mutex::new(Vec::<WireTraceEvent>::new()));
    let sink = events.clone();
    let mut client = GmpClient::connect_with_wire_trace(
        UnixSocketConnection::with_path(server.socket_path().unwrap()),
        move |event| sink.lock().unwrap().push(event),
    )
    .await
    .unwrap();
    let pair = issue(&mut client).await;
    let next = client.refresh_token(rotate(&pair)).await.unwrap();
    client.logout(revoke(&next)).await.unwrap();
    for event in events.lock().unwrap().iter() {
        let xml = String::from_utf8_lossy(&event.bytes);
        for secret in [
            &pair.token,
            &pair.refresh_token,
            &next.token,
            &next.refresh_token,
        ] {
            assert!(!xml.contains(secret.as_deref().unwrap()));
        }
    }
    server.shutdown().await;
}

#[tokio::test]
async fn version_and_optional_discovery_do_not_block_pre_auth_flows() {
    for version in [GmpVersion::V22_7, GmpVersion::V22_8] {
        let server = MockGmpServer::builder().mode(ServerMode::Fixture).version(version)
            .override_response("refresh_token", "<refresh_token_response status=\"503\" status_text=\"Token refresh unavailable\"/>")
            .override_response("help", "<help_response status=\"200\" status_text=\"OK\"><schema format=\"XML\"><command><name>authenticate</name></command></schema></help_response>")
            .unix_socket_auto().build().await.unwrap();
        let mut client = connect(&server).await;
        let error = client
            .refresh_token(RefreshTokenRequest::new("access", "refresh"))
            .await
            .unwrap_err();
        assert!(
            matches!(error, gvm_client::GvmError::Server { status: 503, message } if message == "Token refresh unavailable")
        );
        assert_eq!(
            client.command_support("refresh_token"),
            CommandSupport::AvailabilityUnknown
        );
        client.discover_commands().await.unwrap();
        assert_eq!(
            client.command_support("refresh_token"),
            CommandSupport::NotAdvertised
        );
        server.clear_history();
        assert!(client
            .refresh_token(RefreshTokenRequest::new("access", "refresh"))
            .await
            .is_err());
        assert!(server.command_history().is_empty());
        server.shutdown().await;
    }
    let server = MockGmpServer::builder()
        .mode(ServerMode::Stateful)
        .version(GmpVersion::V22_4)
        .credentials("admin", "secret")
        .unix_socket_auto()
        .build()
        .await
        .unwrap();
    let mut client = connect(&server).await;
    assert!(matches!(
        client.command_support("refresh_token"),
        CommandSupport::UnsupportedVersion { .. }
    ));
    let response = client
        .authenticate(AuthenticateRequest::new("admin", "secret"))
        .await
        .unwrap();
    assert!(response.token.is_none());
    assert!(response.refresh_token.is_none());
    client.logout(LogoutRequest::new()).await.unwrap();
    server.shutdown().await;
}

#[tokio::test]
async fn renewal_modes_rotate_expired_access_without_changing_connection_state() {
    for renew in [None, Some(false), Some(true)] {
        let (server, store) = setup().await;
        let mut issuer = connect(&server).await;
        let pair = issue(&mut issuer).await;
        issuer.logout(LogoutRequest::new()).await.unwrap();
        let mut client = connect(&server).await;
        store.advance_token_clock(120);
        let mut request = rotate(&pair);
        request.renew = renew;
        let replacement = client.refresh_token(request).await.unwrap();
        assert_ne!(replacement.token, pair.token);
        assert_ne!(replacement.refresh_token, pair.refresh_token);
        let original_deadline = pair.refresh_token_expiration_time.unwrap();
        let deadline = replacement.refresh_token_expiration_time.unwrap();
        if renew == Some(false) {
            assert_eq!(deadline, original_deadline);
        } else {
            assert!(deadline >= original_deadline + 120);
        }
        assert_eq!(server.authenticated_session_count(), 0);
        client
            .authenticate(AuthenticateRequest::with_token(
                replacement.token.clone().unwrap(),
            ))
            .await
            .unwrap();
        let mut request = rotate(&replacement);
        request.renew = renew;
        let next = client.refresh_token(request).await.unwrap();
        assert_ne!(next.token, replacement.token);
        assert_ne!(next.refresh_token, replacement.refresh_token);
        assert_eq!(server.authenticated_session_count(), 1);
        let mut replay = rotate(&pair);
        replay.renew = renew;
        assert!(client.refresh_token(replay).await.is_err());
        assert!(client.refresh_token(rotate(&next)).await.is_err());
        client.logout(LogoutRequest::new()).await.unwrap();
        server.shutdown().await;
    }
}

#[tokio::test]
async fn rotation_without_renewal_expires_at_original_deadline_and_cannot_be_revived() {
    for renew in [None, Some(false), Some(true)] {
        let (server, store) = setup().await;
        let mut client = connect(&server).await;
        let pair = issue(&mut client).await;
        store.advance_token_clock(120);
        let mut request = rotate(&pair);
        request.renew = renew;
        let replacement = client.refresh_token(request).await.unwrap();
        store.advance_token_clock(780);
        let mut request = rotate(&replacement);
        request.renew = Some(true);
        if renew == Some(false) {
            assert!(client.refresh_token(request).await.is_err());
        } else {
            let next = client.refresh_token(request).await.unwrap();
            store.advance_token_clock(900);
            let mut request = rotate(&next);
            request.renew = Some(true);
            assert!(client.refresh_token(request).await.is_err());
        }
        assert_eq!(server.authenticated_session_count(), 1);
        client.logout(LogoutRequest::new()).await.unwrap();
        server.shutdown().await;
    }
}

#[tokio::test]
async fn malformed_renew_is_rejected_without_consuming_the_refresh_token() {
    let (server, _) = setup().await;
    let mut client = connect(&server).await;
    let pair = issue(&mut client).await;
    for renew in ["", "true", "false", "2"] {
        let xml = format!("<refresh_token renew=\"{renew}\"><token>{}</token><refresh_token>{}</refresh_token></refresh_token>", pair.token.as_deref().unwrap(), pair.refresh_token.as_deref().unwrap());
        assert!(
            matches!(client.call(xml.as_bytes()).await, Err(gvm_client::GvmError::Server { status: 400, message }) if message == "Invalid renew attribute")
        );
        assert_eq!(server.authenticated_session_count(), 1);
    }
    let mut request = rotate(&pair);
    request.renew = Some(false);
    let replacement = client.refresh_token(request).await.unwrap();
    assert_eq!(
        replacement.refresh_token_expiration_time,
        pair.refresh_token_expiration_time
    );
    server.shutdown().await;
}
