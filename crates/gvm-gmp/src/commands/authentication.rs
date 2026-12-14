// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

//! Canonical pre-authentication request.

use std::fmt;

use gvm_protocol::{Request as _, XmlCommand};

use crate::responses::{AuthenticateResponse, LogoutResponse, RefreshTokenResponse};
use crate::{GmpCommand, GmpRequest, GmpRequestCodec, GmpRequestError, GmpVersion};

/// Credentials accepted by current gvmd authentication.
#[derive(Clone, PartialEq, Eq)]
pub enum AuthenticationCredentials {
    /// Authenticate with a username and password.
    UsernamePassword {
        /// Login name.
        username: String,
        /// Login password.
        password: String,
    },
    /// Authenticate with a previously issued access token.
    Token {
        /// Opaque access token.
        token: String,
    },
}

impl fmt::Debug for AuthenticationCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UsernamePassword { .. } => f
                .debug_struct("UsernamePassword")
                .field("credentials", &"[REDACTED]")
                .finish(),
            Self::Token { .. } => f
                .debug_struct("Token")
                .field("credentials", &"[REDACTED]")
                .finish(),
        }
    }
}

/// Canonical `authenticate` request.
#[derive(Clone)]
pub struct AuthenticateRequest {
    /// Credentials to present.
    pub credentials: AuthenticationCredentials,
    /// Whether a successful password authentication should return an access token.
    pub request_token: Option<bool>,
}

impl AuthenticateRequest {
    /// Create a username/password authentication request.
    #[must_use]
    pub fn new(username: impl Into<String>, password: impl Into<String>) -> Self {
        Self {
            credentials: AuthenticationCredentials::UsernamePassword {
                username: username.into(),
                password: password.into(),
            },
            request_token: None,
        }
    }

    /// Create an access-token authentication request.
    #[must_use]
    pub fn with_token(token: impl Into<String>) -> Self {
        Self {
            credentials: AuthenticationCredentials::Token {
                token: token.into(),
            },
            request_token: None,
        }
    }
}

impl fmt::Debug for AuthenticateRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AuthenticateRequest")
            .field("credentials", &"[REDACTED]")
            .field("request_token", &self.request_token)
            .finish()
    }
}

impl GmpRequestCodec for AuthenticateRequest {
    fn validate(&self) -> Result<(), GmpRequestError> {
        match &self.credentials {
            AuthenticationCredentials::UsernamePassword { username, password } => {
                validate_secret(username, "username")?;
                validate_secret(password, "password")
            }
            AuthenticationCredentials::Token { token } => validate_secret(token, "token"),
        }
    }

    fn command(&self) -> Option<GmpCommand> {
        Some(GmpCommand::new("authenticate"))
    }

    fn encode(&self, _version: GmpVersion) -> Result<Vec<u8>, GmpRequestError> {
        self.validate()?;
        let mut command = XmlCommand::new("authenticate");
        if let Some(request_token) = self.request_token {
            command.set_attribute("token", if request_token { "1" } else { "0" });
        }
        let credentials = command.add_element("credentials");
        match &self.credentials {
            AuthenticationCredentials::UsernamePassword { username, password } => {
                credentials.add_child_with_text("username", username);
                credentials.add_child_with_text("password", password);
            }
            AuthenticationCredentials::Token { token } => {
                credentials.add_child_with_text("token", token);
            }
        }
        Ok(command.to_bytes())
    }
}

impl GmpRequest for AuthenticateRequest {
    type Response = AuthenticateResponse;
}

fn validate_secret(value: &str, field: &'static str) -> Result<(), GmpRequestError> {
    if value.is_empty() {
        return Err(GmpRequestError::invalid_field(field, "must not be empty"));
    }
    if value.chars().all(|character| {
        matches!(character, '\u{9}' | '\u{A}' | '\u{D}')
            || matches!(
                character as u32,
                0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF
            )
    }) {
        Ok(())
    } else {
        Err(GmpRequestError::invalid_field(
            field,
            "must contain only XML 1.0 characters",
        ))
    }
}

/// Rotate a token pair without authenticating the connection. Access may be expired.
#[derive(Clone)]
pub struct RefreshTokenRequest {
    /// Opaque access JWT.
    pub token: String,
    /// Current refresh secret.
    pub refresh_token: String,
    /// Renew the session lifetime (`true`) or preserve its deadline (`false`).
    /// Omission preserves the server default (renewal on supporting gvmd builds).
    pub renew: Option<bool>,
}
impl RefreshTokenRequest {
    /// Create a rotation request; keep both replacement tokens on success.
    #[must_use]
    pub fn new(token: impl Into<String>, refresh_token: impl Into<String>) -> Self {
        Self {
            token: token.into(),
            refresh_token: refresh_token.into(),
            renew: None,
        }
    }
}
impl fmt::Debug for RefreshTokenRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RefreshTokenRequest")
            .field("credentials", &"[REDACTED]")
            .finish()
    }
}
impl GmpRequestCodec for RefreshTokenRequest {
    fn validate(&self) -> Result<(), GmpRequestError> {
        validate_secret(&self.token, "token")?;
        validate_secret(&self.refresh_token, "refresh_token")
    }
    fn command(&self) -> Option<GmpCommand> {
        Some(GmpCommand::new("refresh_token"))
    }
    fn encode(&self, _version: GmpVersion) -> Result<Vec<u8>, GmpRequestError> {
        self.validate()?;
        let mut command = XmlCommand::new("refresh_token");
        if let Some(renew) = self.renew {
            command.set_attribute("renew", if renew { "1" } else { "0" });
        }
        command.add_element("token").set_text(&self.token);
        command
            .add_element("refresh_token")
            .set_text(&self.refresh_token);
        Ok(command.to_bytes())
    }
}
impl GmpRequest for RefreshTokenRequest {
    type Response = RefreshTokenResponse;
}

/// Log out this connection, optionally revoking a refresh session.
/// Successful token logout also clears connection authentication; issued access
/// JWTs remain valid until expiry. Disconnect alone never revokes refresh tokens.
#[derive(Clone, Default)]
pub struct LogoutRequest {
    /// Access JWT (may be expired); must be paired with a refresh token.
    pub token: Option<String>,
    /// Refresh token identifying the session to revoke.
    pub refresh_token: Option<String>,
}
impl LogoutRequest {
    /// Log out the connection only.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
    /// Revoke a token session, including before connection authentication.
    #[must_use]
    pub fn with_tokens(token: impl Into<String>, refresh_token: impl Into<String>) -> Self {
        Self {
            token: Some(token.into()),
            refresh_token: Some(refresh_token.into()),
        }
    }
}
impl fmt::Debug for LogoutRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LogoutRequest")
            .field("credentials", &"[REDACTED]")
            .finish()
    }
}
impl GmpRequestCodec for LogoutRequest {
    fn validate(&self) -> Result<(), GmpRequestError> {
        match (&self.token, &self.refresh_token) {
            (None, None) => Ok(()),
            (Some(token), Some(refresh)) => {
                validate_secret(token, "token")?;
                validate_secret(refresh, "refresh_token")
            }
            _ => Err(GmpRequestError::invalid_combination(
                &["token", "refresh_token"],
                "must be supplied together",
            )),
        }
    }
    fn command(&self) -> Option<GmpCommand> {
        Some(GmpCommand::new("logout"))
    }
    fn encode(&self, _version: GmpVersion) -> Result<Vec<u8>, GmpRequestError> {
        self.validate()?;
        let mut command = XmlCommand::new("logout");
        if let (Some(token), Some(refresh)) = (&self.token, &self.refresh_token) {
            command.set_attribute("token", "1");
            command.add_element("token").set_text(token);
            command.add_element("refresh_token").set_text(refresh);
        }
        Ok(command.to_bytes())
    }
}
impl GmpRequest for LogoutRequest {
    type Response = LogoutResponse;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_and_token_modes_encode_and_redact() {
        let mut password = AuthenticateRequest::new("admin", "pass");
        password.request_token = Some(true);
        assert_eq!(
            password.encode(GmpVersion(22, 8)).expect("valid request"),
            b"<authenticate token=\"1\"><credentials><username>admin</username><password>pass</password></credentials></authenticate>"
        );

        let token = AuthenticateRequest::with_token("token-secret");
        assert_eq!(
            token.encode(GmpVersion(22, 8)).expect("valid request"),
            b"<authenticate><credentials><token>token-secret</token></credentials></authenticate>"
        );

        for debug in [format!("{password:?}"), format!("{token:?}")] {
            assert!(debug.contains("[REDACTED]"));
            assert!(!debug.contains("admin"));
            assert!(!debug.contains("pass"));
            assert!(!debug.contains("token-secret"));
        }
    }

    #[test]
    fn empty_credentials_fail_without_retaining_values() {
        let error = AuthenticateRequest::new("", "secret")
            .validate()
            .expect_err("empty username must fail");
        assert_eq!(
            error,
            GmpRequestError::invalid_field("username", "must not be empty")
        );
        assert!(!error.to_string().contains("secret"));
    }
}
