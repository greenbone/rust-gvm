// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG
#![allow(missing_docs, clippy::unwrap_used)]

use gvm_gmp::commands::agents::{
    AgentConfigOpts, AgentFileSearchConfig, ModifyAgentControlScanConfigRequest, ModifyAgentRequest,
};
use gvm_gmp::{EntityId, GmpRequestCodec, GmpVersion};

#[test]
fn file_search_preserves_omission_empty_section_clear_and_paths_in_both_commands() {
    let cases = [
        (None, ""),
        (Some(AgentFileSearchConfig::default()), "<file_search/>"),
        (
            Some(AgentFileSearchConfig { excluded_paths: Some(vec![]) }),
            r#"<file_search><excluded_paths is_list="1"/></file_search>"#,
        ),
        (
            Some(AgentFileSearchConfig {
                excluded_paths: Some(vec![
                    r"C:\Program Files\Agent".into(),
                    r"C:\\doubled\\path".into(),
                    r"\\server\share\directory".into(),
                    "  /space & <tag> \"quote\" 'apostrophe'\t\n  ".into(),
                ]),
            }),
            concat!(
                r#"<file_search><excluded_paths is_list="1"><item>C:\Program Files\Agent</item>"#,
                r"<item>C:\\doubled\\path</item>",
                r"<item>\\server\share\directory</item>",
                "<item>  /space &amp; &lt;tag&gt; &quot;quote&quot; &apos;apostrophe&apos;\t\n  </item>",
                "</excluded_paths></file_search>"
            ),
        ),
    ];
    for (file_search, expected_section) in cases {
        let config = AgentConfigOpts {
            file_search,
            ..Default::default()
        };
        let mut agent = ModifyAgentRequest::new(vec![EntityId::new("agent-1").unwrap()]);
        agent.config = Some(config.clone());
        let mut controller =
            ModifyAgentControlScanConfigRequest::new(EntityId::new("controller-1").unwrap());
        controller.agent_defaults = Some(config);
        let (agent_config, defaults) = if expected_section.is_empty() {
            ("<config/>".to_string(), "<agent_defaults/>".to_string())
        } else {
            (
                format!("<config>{expected_section}</config>"),
                format!("<agent_defaults>{expected_section}</agent_defaults>"),
            )
        };
        assert_eq!(
            String::from_utf8(agent.encode(GmpVersion(22, 8)).unwrap()).unwrap(),
            format!(
                r#"<modify_agent><agents><agent id="agent-1"/></agents>{agent_config}</modify_agent>"#
            )
        );
        assert_eq!(
            String::from_utf8(controller.encode(GmpVersion(22, 8)).unwrap()).unwrap(),
            format!(
                r#"<modify_agent_control_scan_config agent_control_id="controller-1"><config_defaults>{defaults}</config_defaults></modify_agent_control_scan_config>"#
            )
        );
    }
}
