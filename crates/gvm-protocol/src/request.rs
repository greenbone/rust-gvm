// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

//! GMP request trait.

use crate::ProtocolError;

/// A GMP request that can be serialized to XML bytes.
pub trait Request: Send {
    /// Serialize this request to GMP XML bytes.
    ///
    /// For implementations that check caller-provided structure (such as
    /// [`crate::XmlCommand`]), use [`Self::try_to_bytes`] to handle invalid
    /// requests without panicking.
    fn to_bytes(&self) -> Vec<u8>;

    /// Serialize this request, checking its structure if supported by the implementation.
    ///
    /// The default preserves the behavior of existing request implementations,
    /// including raw bytes supplied by the caller.
    ///
    /// # Errors
    /// Returns a protocol error if this implementation rejects the request.
    fn try_to_bytes(&self) -> Result<Vec<u8>, ProtocolError> {
        Ok(self.to_bytes())
    }

    /// Return a semantic command name when a helper shares a wire command name
    /// with older GMP behavior.
    fn semantic_command_name(&self) -> Option<&'static str> {
        None
    }
}

/// Blanket implementation: anything that is a `Request` can be converted to bytes.
impl Request for Vec<u8> {
    fn to_bytes(&self) -> Vec<u8> {
        self.clone()
    }
}

impl Request for &[u8] {
    fn to_bytes(&self) -> Vec<u8> {
        self.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vec_u8_request() {
        let data = b"<get_version/>".to_vec();
        assert_eq!(data.to_bytes(), b"<get_version/>");
    }

    #[test]
    fn test_slice_request() {
        let data: &[u8] = b"<get_tasks/>";
        assert_eq!(data.to_bytes(), b"<get_tasks/>");
    }
}
