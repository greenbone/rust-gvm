// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

use crate::{GmpClient, GvmError};
use gvm_connection::GvmConnection;
use gvm_gmp::commands::authentication::{AuthenticateRequest, LogoutRequest, RefreshTokenRequest};
use gvm_gmp::commands::version::GetVersionRequest;
use gvm_gmp::responses::{
    AuthenticateResponse, GetVersionResponse, LogoutResponse, RefreshTokenResponse,
};

impl<C: GvmConnection + Send> GmpClient<C> {
    // ── Version & Auth ────────────────────────────────────────────────────────

    /// Send a `get_version` request and return a typed [`GetVersionResponse`].
    ///
    /// # Errors
    /// Returns an error if the request fails or response parsing fails.
    pub async fn get_version(
        &mut self,
        request: GetVersionRequest,
    ) -> Result<GetVersionResponse, GvmError> {
        self.execute(request).await
    }

    /// Send an `authenticate` request and return a typed [`AuthenticateResponse`].
    ///
    /// # Errors
    /// Returns an error if the request fails or response parsing fails.
    pub async fn authenticate(
        &mut self,
        request: AuthenticateRequest,
    ) -> Result<AuthenticateResponse, GvmError> {
        self.execute(request).await
    }
    /// Rotate tokens without changing connection authentication.
    /// `request.renew` selects session renewal or preservation of its deadline;
    /// omission keeps the server default. Both tokens rotate in every mode.
    /// # Errors
    /// Preserves validation, transport and server errors.
    pub async fn refresh_token(
        &mut self,
        request: RefreshTokenRequest,
    ) -> Result<RefreshTokenResponse, GvmError> {
        self.execute(request).await
    }
    /// Log out this connection and optionally revoke a refresh session.
    /// # Errors
    /// Preserves validation, transport and server errors.
    pub async fn logout(&mut self, request: LogoutRequest) -> Result<LogoutResponse, GvmError> {
        self.execute(request).await
    }
}
