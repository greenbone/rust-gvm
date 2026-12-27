// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

//! Bounded, non-cryptographic token lifecycle model. Never use as an auth service.
use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

#[derive(Default)]
pub(crate) struct TokenState {
    access: HashMap<String, i64>,
    refresh: HashMap<String, Refresh>,
    revoked: HashSet<Uuid>,
    offset: i64,
}
struct Refresh {
    session: Uuid,
    expires: i64,
    consumed: bool,
}
impl std::fmt::Debug for TokenState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TokenState")
            .field("tokens", &"[REDACTED]")
            .finish()
    }
}
impl TokenState {
    const LIMIT: usize = 4096;
    fn now(&self) -> i64 {
        i64::try_from(
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_secs(),
        )
        .unwrap_or(i64::MAX)
        .saturating_add(self.offset)
    }
    pub(crate) fn advance(&mut self, seconds: u32) {
        self.offset = self.offset.saturating_add(i64::from(seconds));
    }
    pub(crate) fn valid_access(&self, token: &str) -> bool {
        self.access
            .get(token)
            .is_some_and(|expires| *expires > self.now())
    }
    pub(crate) fn issue(&mut self) -> Option<String> {
        self.pair(Uuid::new_v4(), self.now().saturating_add(900))
    }
    fn pair(&mut self, session: Uuid, expires: i64) -> Option<String> {
        // Hard bounds deliberately reject rather than silently dropping replay history.
        if self.refresh.len() >= Self::LIMIT {
            return None;
        }
        let token = format!("mock-access-{}", Uuid::new_v4());
        let refresh = format!("mock-refresh-{}", Uuid::new_v4());
        let now = self.now();
        self.access.insert(token.clone(), now.saturating_add(60));
        self.refresh.insert(
            refresh.clone(),
            Refresh {
                session,
                expires,
                consumed: false,
            },
        );
        Some(format!("<token>{token}</token><refresh_token>{refresh}</refresh_token><refresh_token_expiration_time>{expires}</refresh_token_expiration_time>"))
    }
    pub(crate) fn rotate(
        &mut self,
        access: &str,
        refresh: &str,
        renew: Option<bool>,
    ) -> Option<String> {
        if !self.access.contains_key(access) {
            return None;
        }
        let record = self.refresh.get(refresh)?;
        let session = record.session;
        if self.revoked.contains(&session) {
            return None;
        }
        if record.consumed {
            self.revoked.insert(session);
            return None;
        }
        if record.expires <= self.now() || self.refresh.len() >= Self::LIMIT {
            return None;
        }
        let expires = if renew.unwrap_or(true) {
            self.now().saturating_add(900)
        } else {
            record.expires
        };
        self.refresh.get_mut(refresh)?.consumed = true;
        self.pair(session, expires)
    }
    pub(crate) fn revoke(&mut self, access: &str, refresh: &str) -> bool {
        if !self.access.contains_key(access) {
            return false;
        }
        let Some(record) = self.refresh.get(refresh) else {
            return false;
        };
        self.revoked.insert(record.session);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_bounded_and_never_accepted_before_issuance() {
        let mut state = TokenState::default();
        assert!(!state.valid_access("mock-token"));
        assert!(state.rotate("unknown", "unknown", None).is_none());
        assert!(!state.revoke("unknown", "unknown"));
        for _ in 0..TokenState::LIMIT {
            assert!(state.issue().is_some());
        }
        assert!(state.issue().is_none());
        assert_eq!(state.access.len(), TokenState::LIMIT);
        assert_eq!(state.refresh.len(), TokenState::LIMIT);
        assert!(!format!("{state:?}").contains("mock-access"));
    }
    #[test]
    fn expired_consumed_replay_revokes_session_and_capacity_does_not_consume() {
        let mut state = TokenState::default();
        let first = state.issue().unwrap();
        let access = crate::command_parser::parse_element_text(first.as_bytes(), "token").unwrap();
        let refresh =
            crate::command_parser::parse_element_text(first.as_bytes(), "refresh_token").unwrap();
        let next = state.rotate(&access, &refresh, None).unwrap();
        state.advance(901);
        assert!(state.rotate(&access, &refresh, None).is_none());
        let next_refresh =
            crate::command_parser::parse_element_text(next.as_bytes(), "refresh_token").unwrap();
        assert!(state
            .revoked
            .contains(&state.refresh[&next_refresh].session));

        let mut state = TokenState::default();
        let first = state.issue().unwrap();
        let access = crate::command_parser::parse_element_text(first.as_bytes(), "token").unwrap();
        let refresh =
            crate::command_parser::parse_element_text(first.as_bytes(), "refresh_token").unwrap();
        for _ in 1..TokenState::LIMIT {
            state.issue().unwrap();
        }
        assert!(state.rotate(&access, &refresh, None).is_none());
        assert!(!state.refresh[&refresh].consumed);
        assert!(!state.revoked.contains(&state.refresh[&refresh].session));
    }
}
