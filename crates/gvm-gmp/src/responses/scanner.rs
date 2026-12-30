// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

//! Scanner response models.

use gvm_protocol::Response;

use crate::{
    responses::common::{
        count_info, optional_u16, parse_bool, parse_document, parse_entity_id, parse_entity_meta,
        parse_named_entity, status_from_response, ActionResponse, CountInfo, EntityMeta,
        NamedEntity, ParseError, XmlNode,
    },
    GmpResponse, GmpVersion,
};

/// Defaults returned by an Agent Control scanner.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct AgentControlConfigDefaults {
    /// Default configuration used for agents managed by this scanner.
    pub agent_defaults: Option<crate::responses::agent::AgentConfig>,
    /// Whether agents should update automatically, when reported.
    pub update_to_latest: Option<bool>,
}

/// Public identity metadata from the detailed scanner response.
///
/// Scanner parameters and their defaults are not part of this projection.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScannerInfo {
    /// Scanner software identity.
    pub scanner: Option<ScannerComponentInfo>,
    /// Daemon software identity.
    pub daemon: Option<ScannerComponentInfo>,
    /// Protocol identity.
    pub protocol: Option<ScannerComponentInfo>,
    /// Backend-provided scanner description.
    pub description: Option<String>,
}

/// Name and version of one scanner component, when provided by gvmd.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ScannerComponentInfo {
    /// Component name.
    pub name: Option<String>,
    /// Component version.
    pub version: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Scanner {
    pub meta: EntityMeta,
    /// Open gvmd type value; `12` denotes the predefined Scan Cluster `OpenVASD` scanner.
    pub scanner_type: Option<String>,
    /// Feature availability when reported. Omission does not establish availability.
    pub disabled: Option<bool>,
    /// Public scanner metadata, absent when details are omitted or empty.
    pub info: Option<ScannerInfo>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub relay_host: Option<String>,
    pub relay_port: Option<u16>,
    pub ca_pub: Option<String>,
    pub credential: Option<NamedEntity>,
    /// Agent Control defaults, absent on other scanner types or unavailable servers.
    pub agent_control_config_defaults: Option<AgentControlConfigDefaults>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct GetScannersResponse {
    pub status: u16,
    pub status_text: String,
    pub items: Vec<Scanner>,
    pub counts: CountInfo,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct CreateScannerResponse {
    pub status: u16,
    pub status_text: String,
    pub id: crate::EntityId,
}

impl ScannerInfo {
    fn from_node(node: &XmlNode) -> Option<Self> {
        fn component(node: &XmlNode, name: &str) -> Option<ScannerComponentInfo> {
            let node = node.child(name)?;
            let info = ScannerComponentInfo {
                name: node.optional_child_text("name"),
                version: node.optional_child_text("version"),
            };
            (info.name.is_some() || info.version.is_some()).then_some(info)
        }

        let info = Self {
            scanner: component(node, "scanner"),
            daemon: component(node, "daemon"),
            protocol: component(node, "protocol"),
            description: node.optional_child_text("description"),
        };
        (info.scanner.is_some()
            || info.daemon.is_some()
            || info.protocol.is_some()
            || info.description.is_some())
        .then_some(info)
    }
}

impl Scanner {
    fn from_node(node: &XmlNode) -> Result<Self, ParseError> {
        Ok(Self {
            meta: parse_entity_meta(node)?,
            scanner_type: node.optional_child_text("type"),
            disabled: node
                .optional_child_text("disabled")
                .map(|value| parse_bool(&value, "disabled"))
                .transpose()?,
            info: node.child("info").and_then(ScannerInfo::from_node),
            host: node.optional_child_text("host"),
            port: optional_u16(node, "port", "port")?,
            relay_host: node.optional_child_text("relay_host"),
            relay_port: optional_u16(node, "relay_port", "relay_port")?.filter(|port| *port != 0),
            ca_pub: node.optional_child_text("ca_pub"),
            credential: parse_named_entity(node, "credential")?,
            agent_control_config_defaults: node
                .child("agent_control_config_defaults")
                .map(|defaults| {
                    Ok::<_, ParseError>(AgentControlConfigDefaults {
                        agent_defaults: defaults
                            .child("agent_defaults")
                            .map(crate::responses::agent::AgentConfig::from_node)
                            .transpose()?,
                        update_to_latest: defaults
                            .child("agent_control_defaults")
                            .and_then(|control| control.optional_child_text("update_to_latest"))
                            .map(|value| {
                                crate::responses::common::parse_bool(&value, "update_to_latest")
                            })
                            .transpose()?,
                    })
                })
                .transpose()?,
        })
    }
}

impl GetScannersResponse {
    pub fn from_response(response: &Response) -> Result<Self, ParseError> {
        let (status, status_text) = status_from_response(response)?;
        let root = parse_document(response.data())?;
        let items = root
            .children_named("scanner")
            .map(Scanner::from_node)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            status,
            status_text,
            items,
            counts: count_info(&root, "scanner_count")?,
        })
    }
}

impl GmpResponse for GetScannersResponse {
    fn decode(response: &Response, _version: GmpVersion) -> Result<Self, ParseError> {
        Self::from_response(response)
    }
}

impl CreateScannerResponse {
    pub fn from_response(response: &Response) -> Result<Self, ParseError> {
        let (status, status_text) = status_from_response(response)?;
        let root = parse_document(response.data())?;
        let id = parse_entity_id(
            root.attr("id")
                .ok_or_else(|| ParseError::MissingElement("id".to_string()))?,
            "id",
        )?;
        Ok(Self {
            status,
            status_text,
            id,
        })
    }
}

impl GmpResponse for CreateScannerResponse {
    fn decode(response: &Response, _version: GmpVersion) -> Result<Self, ParseError> {
        Self::from_response(response)
    }
}

pub type ModifyScannerResponse = ActionResponse;
pub type DeleteScannerResponse = ActionResponse;
pub type VerifyScannerResponse = ActionResponse;

#[cfg(test)]
mod tests {
    use gvm_protocol::Response;

    use super::*;

    #[test]
    fn parses_multiple_scanners() {
        let response = Response::from(
            r#"<get_scanners_response status="200" status_text="OK">
                <scanner id="scanner-1">
                    <owner><name>admin</name></owner>
                    <name>Default Scanner</name>
                    <comment>primary</comment>
                    <creation_time>2026-01-01T00:00:00Z</creation_time>
                    <modification_time>2026-01-02T00:00:00Z</modification_time>
                    <writable>1</writable>
                    <in_use>0</in_use>
                    <type>OpenVAS</type>
                    <host>127.0.0.1</host>
                    <port>9390</port>
                    <relay_host>relay.example</relay_host>
                    <relay_port>9391</relay_port>
                    <ca_pub>CA certificate</ca_pub>
                    <credential id="cred-1"><name>OSP Credential</name></credential>
                </scanner>
                <scanner id="scanner-2">
                    <name>Secondary Scanner</name>
                    <relay_host></relay_host>
                    <relay_port>0</relay_port>
                </scanner>
                <scanner_count>2<filtered>2</filtered></scanner_count>
            </get_scanners_response>"#,
        );

        let parsed = GetScannersResponse::from_response(&response).expect("scanners parse");

        assert_eq!(parsed.items.len(), 2);
        assert_eq!(parsed.items[0].scanner_type.as_deref(), Some("OpenVAS"));
        assert_eq!(parsed.items[0].port, Some(9390));
        assert_eq!(parsed.items[0].relay_host.as_deref(), Some("relay.example"));
        assert_eq!(parsed.items[0].relay_port, Some(9391));
        assert_eq!(parsed.items[0].ca_pub.as_deref(), Some("CA certificate"));
        assert!(parsed.items[0].meta.writable);
        assert!(!parsed.items[0].meta.in_use);
        assert_eq!(
            parsed.items[0]
                .meta
                .owner
                .as_ref()
                .map(|owner| owner.name.as_str()),
            Some("admin")
        );
        assert_eq!(
            parsed.items[0]
                .credential
                .as_ref()
                .map(|credential| credential.name.as_str()),
            Some("OSP Credential")
        );
        assert_eq!(parsed.items[1].relay_host, None);
        assert_eq!(parsed.items[1].relay_port, None);
    }

    #[test]
    fn parses_empty_scanners() {
        let response = Response::from(
            r#"<get_scanners_response status="200" status_text="OK"><scanner_count>0<filtered>0</filtered></scanner_count></get_scanners_response>"#,
        );

        let parsed = GetScannersResponse::from_response(&response).expect("scanners parse");

        assert!(parsed.items.is_empty());
        assert_eq!(parsed.counts.total, Some(0));
    }

    #[test]
    fn parses_create_scanner_response() {
        let response = Response::from(
            r#"<create_scanner_response status="201" status_text="OK, resource created" id="scanner-1"/>"#,
        );

        let parsed = CreateScannerResponse::from_response(&response).expect("create parses");

        assert_eq!(parsed.id.as_str(), "scanner-1");
    }

    #[test]
    fn rejects_server_error() {
        let response =
            Response::from(r#"<get_scanners_response status="503" status_text="Unavailable"/>"#);

        let error = GetScannersResponse::from_response(&response).expect_err("error expected");

        assert!(matches!(
            error,
            ParseError::ServerError {
                status: 503,
                message
            } if message == "Unavailable"
        ));
    }

    #[test]
    fn classifies_permission_denied_create_scanner_response() {
        let response = Response::from(
            r#"<create_scanner_response status="400" status_text="Permission denied"/>"#,
        );

        let error = CreateScannerResponse::from_response(&response)
            .expect_err("permission denial should be a server error");

        assert_eq!(
            error.server_error_kind(),
            Some(crate::GmpServerErrorKind::PermissionDenied)
        );
        assert!(matches!(
            error,
            ParseError::ServerError {
                status: 400,
                message
            } if message == "Permission denied"
        ));
    }

    #[test]
    fn parses_missing_optional_scanner_fields() {
        let response = Response::from(
            r#"<get_scanners_response status="200" status_text="OK">
                <scanner id="scanner-1">
                    <name>Only Required</name>
                </scanner>
            </get_scanners_response>"#,
        );

        let parsed = GetScannersResponse::from_response(&response).expect("scanners parse");
        let scanner = &parsed.items[0];

        assert_eq!(scanner.host, None);
        assert_eq!(scanner.port, None);
        assert_eq!(scanner.relay_host, None);
        assert_eq!(scanner.relay_port, None);
        assert_eq!(scanner.ca_pub, None);
        assert_eq!(scanner.credential, None);
    }
}
