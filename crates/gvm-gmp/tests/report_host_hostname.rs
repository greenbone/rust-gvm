// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

#![allow(missing_docs)]

use gvm_gmp::responses::GetReportHostsResponse;
use gvm_protocol::Response;

#[test]
fn report_host_hostname_preserves_gvmd_values_and_optional_shapes() {
    // GVMD emits the selected hostname (including any FQDN fallback) as a
    // direct child, not as a replacement for the host name. A detail is not
    // a substitute when the direct child is absent or empty.
    let response = Response::from(
        r#"<get_report_hosts_response status="200" status_text="OK">
            <host><ip>192.0.2.1</ip><hostname>scanner &amp; lab</hostname></host>
            <host><ip>192.0.2.2</ip><hostname>scan.example.test</hostname>
                <detail><name>fqdn</name><value>scan.example.test</value></detail>
            </host>
            <host><ip>192.0.2.3</ip><hostname></hostname></host>
            <host><ip>192.0.2.4</ip></host>
            <host><ip>192.0.2.5</ip><detail><name>fqdn</name><value>detail.example.test</value></detail></host>
            <host id="older"><name>legacy label</name><hostname>legacy.example.test</hostname></host>
        </get_report_hosts_response>"#,
    );
    let hosts = GetReportHostsResponse::from_response(&response).expect("report hosts parse");
    let projected: Vec<_> = hosts
        .items
        .iter()
        .map(|host| (host.name.as_deref(), host.hostname.as_deref()))
        .collect();
    assert_eq!(
        projected,
        [
            (None, Some("scanner & lab")),
            (None, Some("scan.example.test")),
            (None, None),
            (None, None),
            (None, None),
            (Some("legacy label"), Some("legacy.example.test")),
        ]
    );
}
