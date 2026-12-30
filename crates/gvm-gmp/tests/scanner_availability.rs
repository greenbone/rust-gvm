// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

//! Source-shaped scanner and task-start response coverage.

use gvm_gmp::{
    responses::{GetScannersResponse, StartTaskResponse},
    GmpServerErrorKind,
};
use gvm_protocol::Response;

#[test]
fn scanner_reads_preserve_cluster_availability_and_only_nonempty_public_details() {
    // Match gvmd's detailed type-12 response, with legacy and explicit-false
    // cases to ensure omission never becomes an inferred availability value.
    let response = Response::from(
        r#"<get_scanners_response status="200" status_text="OK">
            <scanner id="cluster">
                <name>Scan Cluster OpenVASD</name><type>12</type><disabled>1</disabled>
                <info><scanner><name>Scan Cluster OpenVASD</name><version/></scanner>
                    <daemon><name/><version/></daemon><protocol><name/><version/></protocol>
                    <description/><params/>
                </info>
            </scanner>
            <scanner id="legacy"><name>Legacy</name><type>2</type></scanner>
            <scanner id="other">
                <name>Future</name><type>99</type><disabled>0</disabled>
                <info><scanner><name>Scanner</name><version>1.0</version></scanner>
                    <daemon><version>2.0</version></daemon>
                    <protocol><name>API</name></protocol><description>Public &amp; readable</description>
                    <params><param><default>not projected</default></param></params>
                </info>
            </scanner>
            <scanner id="empty"><name>Empty details</name><info><scanner/><description/><params/></info></scanner>
        </get_scanners_response>"#,
    );
    let parsed =
        GetScannersResponse::from_response(&response).expect("successful scanner response");
    let cluster = &parsed.items[0];
    assert_eq!(cluster.scanner_type.as_deref(), Some("12"));
    assert_eq!(cluster.disabled, Some(true));
    let info = cluster.info.as_ref().expect("cluster info");
    let scanner = info.scanner.as_ref().expect("cluster scanner component");
    assert_eq!(scanner.name.as_deref(), Some("Scan Cluster OpenVASD"));
    assert_eq!(scanner.version, None);
    assert_eq!(info.daemon, None);
    assert_eq!(info.protocol, None);
    assert_eq!(info.description, None);

    let legacy = &parsed.items[1];
    assert_eq!(legacy.disabled, None);
    assert_eq!(legacy.info, None);

    let other = &parsed.items[2];
    assert_eq!(other.scanner_type.as_deref(), Some("99"));
    assert_eq!(other.disabled, Some(false));
    let info = other.info.as_ref().expect("future scanner info");
    assert_eq!(
        info.scanner
            .as_ref()
            .and_then(|component| component.version.as_deref()),
        Some("1.0")
    );
    assert_eq!(
        info.daemon
            .as_ref()
            .and_then(|component| component.version.as_deref()),
        Some("2.0")
    );
    assert_eq!(
        info.protocol
            .as_ref()
            .and_then(|component| component.name.as_deref()),
        Some("API")
    );
    assert_eq!(info.description.as_deref(), Some("Public & readable"));
    assert_eq!(parsed.items[3].info, None);
}

#[test]
fn cluster_configuration_error_requires_the_authoritative_status_and_text() {
    for (status, text, expected) in [
        (
            503,
            "Scan cluster is not configured correctly.",
            GmpServerErrorKind::ScanClusterNotConfigured,
        ),
        (503, "Service unavailable", GmpServerErrorKind::Unknown),
        (
            503,
            "Detail: Scan cluster is not configured correctly.",
            GmpServerErrorKind::Unknown,
        ),
        (
            500,
            "Scan cluster is not configured correctly.",
            GmpServerErrorKind::Unknown,
        ),
        (
            400,
            "Required scanner feature is disabled.",
            GmpServerErrorKind::InvalidInput,
        ),
    ] {
        let response = Response::from(
            format!(r#"<start_task_response status="{status}" status_text="{text}"/>"#).as_str(),
        );
        let error = StartTaskResponse::from_response(&response).expect_err("task start failed");
        assert_eq!(error.server_error_kind(), Some(expected));
    }
}
