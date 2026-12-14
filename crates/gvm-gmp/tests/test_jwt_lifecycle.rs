// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG
#![allow(missing_docs, clippy::unwrap_used)]
use gvm_gmp::commands::authentication::{LogoutRequest, RefreshTokenRequest};
use gvm_gmp::responses::{AuthenticateResponse, RefreshTokenResponse};
use gvm_gmp::{GmpRequestCodec, GmpVersion};
use gvm_protocol::Response;

#[test]
fn exact_xml_and_validation_are_secret_safe() {
    let request = RefreshTokenRequest::new("access<&", "refresh>&");
    assert_eq!(request.encode(GmpVersion(22, 7)).unwrap(), b"<refresh_token><token>access&lt;&amp;</token><refresh_token>refresh&gt;&amp;</refresh_token></refresh_token>");
    let logout = LogoutRequest::with_tokens("access<&", "refresh>&");
    assert_eq!(logout.encode(GmpVersion(22, 7)).unwrap(), b"<logout token=\"1\"><token>access&lt;&amp;</token><refresh_token>refresh&gt;&amp;</refresh_token></logout>");
    assert_eq!(
        LogoutRequest::new().encode(GmpVersion(22, 4)).unwrap(),
        b"<logout/>"
    );
    for value in ["", "secret\0"] {
        for request in [
            RefreshTokenRequest::new(value, "secret"),
            RefreshTokenRequest::new("secret", value),
        ] {
            let error = request.validate().unwrap_err();
            assert!(!format!("{error:?} {error} {request:?}").contains("secret"));
        }
        assert!(LogoutRequest::with_tokens(value, "secret")
            .validate()
            .is_err());
        assert!(LogoutRequest::with_tokens("secret", value)
            .validate()
            .is_err());
    }
    for request in [
        LogoutRequest {
            token: Some("secret".into()),
            refresh_token: None,
        },
        LogoutRequest {
            token: None,
            refresh_token: Some("secret".into()),
        },
    ] {
        assert!(!format!("{:?}", request.validate().unwrap_err()).contains("secret"));
    }
    assert!(!format!("{request:?} {logout:?}").contains("access<"));
    assert!(!format!("{request:?} {logout:?}").contains("refresh>"));
}

#[test]
fn renewal_modes_preserve_xml_escaping_validation_and_redaction() {
    for (renew, attribute) in [
        (None, ""),
        (Some(false), " renew=\"0\""),
        (Some(true), " renew=\"1\""),
    ] {
        let mut request = RefreshTokenRequest::new("access<&", "refresh>&");
        assert_eq!(request.renew, None);
        request.renew = renew;
        let expected = format!("<refresh_token{attribute}><token>access&lt;&amp;</token><refresh_token>refresh&gt;&amp;</refresh_token></refresh_token>");
        for version in [GmpVersion(22, 7), GmpVersion(22, 8)] {
            assert_eq!(request.encode(version).unwrap(), expected.as_bytes());
        }
        assert!(!format!("{request:?}").contains("access<"));
        assert!(!format!("{request:?}").contains("refresh>"));
        for value in ["", "secret\0"] {
            for mut invalid in [
                RefreshTokenRequest::new(value, "secret"),
                RefreshTokenRequest::new("secret", value),
            ] {
                invalid.renew = renew;
                let error = invalid.encode(GmpVersion(22, 7)).unwrap_err();
                assert!(!format!("{error:?} {error} {invalid:?}").contains("secret"));
            }
        }
    }
}

#[test]
fn response_pair_expiration_omission_errors_and_redaction() {
    for root in ["authenticate", "refresh_token"] {
        let response = Response::from(format!("<{root}_response status=\"200\" status_text=\"OK\"><token>access-secret</token><refresh_token>refresh-secret</refresh_token><refresh_token_expiration_time>1800000900</refresh_token_expiration_time></{root}_response>").into_bytes());
        let parsed = RefreshTokenResponse::from_response(&response).unwrap();
        assert_eq!(parsed.token.as_deref(), Some("access-secret"));
        assert_eq!(parsed.refresh_token.as_deref(), Some("refresh-secret"));
        assert_eq!(parsed.refresh_token_expiration_time, Some(1_800_000_900));
        assert!(!format!("{parsed:?}").contains("secret"));
    }
    let parsed = AuthenticateResponse::from_response(&Response::from(
        "<authenticate_response status=\"200\" status_text=\"OK\"/>",
    ))
    .unwrap();
    assert_eq!(parsed.refresh_token, None);
    assert_eq!(parsed.refresh_token_expiration_time, None);
    let bad = Response::from("<refresh_token_response status=\"200\" status_text=\"OK\"><refresh_token_expiration_time>secret</refresh_token_expiration_time></refresh_token_response>");
    assert!(!format!(
        "{:?}",
        RefreshTokenResponse::from_response(&bad).unwrap_err()
    )
    .contains("secret"));
    let error = RefreshTokenResponse::from_response(&Response::from(
        "<refresh_token_response status=\"503\" status_text=\"Token refresh unavailable\"/>",
    ))
    .unwrap_err();
    assert!(
        matches!(error, gvm_gmp::responses::ParseError::ServerError {status:503, message} if message == "Token refresh unavailable")
    );
}
