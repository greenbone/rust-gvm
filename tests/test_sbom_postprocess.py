import json
import shutil
import tempfile
import unittest
from contextlib import redirect_stderr
from io import StringIO
from pathlib import Path

from scripts.sbom_postprocess import (
    cargo_download_url,
    conclude_allowed_cargo_license,
    ensure_build_lifecycle,
    ensure_cargo_distribution_reference,
    ensure_dependency_completeness,
    ensure_metadata_license,
    infer_supplier,
    iter_components,
    load_allowed_spdx_identifiers,
    load_workspace_supplier,
    looks_first_party,
    main,
    normalize_spec_version,
    transform_sbom,
)


ROOT = Path(__file__).resolve().parents[1]
FIXTURE = ROOT / "tests" / "fixtures" / "sbom" / "minimal.cdx.json"


class SbomPostprocessTests(unittest.TestCase):
    def test_release_supplier_matches_current_github_repository_owner(self) -> None:
        self.assertEqual(load_workspace_supplier(ROOT / "Cargo.toml"), "greenbone")

    def test_workspace_supplier_defaults_to_current_repository_owner(self) -> None:
        temp_dir = Path(tempfile.mkdtemp(prefix="sbom-workspace-"))
        self.addCleanup(shutil.rmtree, temp_dir)
        cargo_toml = temp_dir / "Cargo.toml"
        cargo_toml.write_text(
            '[workspace]\n[workspace.package]\nrepository = "https://example.com/repo"\n'
        )

        self.assertEqual(load_workspace_supplier(temp_dir / "missing.toml"), "greenbone")
        self.assertEqual(load_workspace_supplier(cargo_toml), "greenbone")
        self.assertEqual(normalize_spec_version(None), "1.6")
        self.assertEqual(normalize_spec_version("1.5"), "1.6")
        self.assertEqual(normalize_spec_version("1.6"), "1.6")

    def test_metadata_license_and_lifecycle_preserve_or_append(self) -> None:
        existing = {
            "licenses": [None, {}, {"license": {"id": "CC0-1.0"}}],
            "lifecycles": [None, {"phase": "build"}],
        }
        ensure_metadata_license(existing)
        ensure_build_lifecycle(existing)
        self.assertEqual(len(existing["licenses"]), 3)
        self.assertEqual(len(existing["lifecycles"]), 2)

        missing = {
            "licenses": [None, {}, {"license": {"id": "MIT"}}],
            "lifecycles": [None, {"phase": "runtime"}],
        }
        ensure_metadata_license(missing)
        ensure_build_lifecycle(missing)
        self.assertEqual(missing["licenses"][-1], {"license": {"id": "CC0-1.0"}})
        self.assertEqual(missing["lifecycles"][-1], {"phase": "build"})

    def test_first_party_and_supplier_fallback_paths(self) -> None:
        repository_url = "https://github.com/clawosiris/rust-gvm"
        self.assertTrue(
            looks_first_party(
                {
                    "externalReferences": [
                        None,
                        {"type": "vcs", "url": repository_url},
                    ]
                },
                repository_url,
            )
        )
        self.assertFalse(
            looks_first_party(
                {"externalReferences": [{"type": "website", "url": repository_url}]},
                repository_url,
            )
        )
        self.assertIsNone(
            infer_supplier(
                {"supplier": {"name": "existing"}}, "clawosiris", repository_url
            )
        )
        self.assertIsNone(
            infer_supplier({"purl": "pkg:generic/example"}, "clawosiris", repository_url)
        )

    def test_transform_injects_metadata_and_suppliers(self) -> None:
        document = json.loads(FIXTURE.read_text())

        transformed = transform_sbom(document, workspace_supplier="clawosiris")

        self.assertEqual(transformed["specVersion"], "1.6")
        self.assertEqual(
            transformed["metadata"]["licenses"],
            [{"license": {"id": "CC0-1.0"}}],
        )
        self.assertEqual(
            transformed["metadata"]["lifecycles"],
            [{"phase": "build"}],
        )
        self.assertEqual(
            transformed["metadata"]["authors"],
            [{"name": "clawosiris"}],
        )
        self.assertEqual(
            transformed["metadata"]["supplier"],
            {"name": "clawosiris"},
        )
        self.assertEqual(
            transformed["metadata"]["component"]["supplier"],
            {"name": "clawosiris"},
        )
        self.assertEqual(
            transformed["components"][0]["supplier"],
            {"name": "clawosiris"},
        )
        self.assertEqual(
            transformed["components"][1]["supplier"],
            {"name": "crates.io"},
        )
        self.assertEqual(
            transformed["components"][1]["externalReferences"],
            [
                {
                    "type": "distribution",
                    "url": (
                        "https://crates.io/api/v1/crates/"
                        "async-trait/0.1.89/download"
                    ),
                }
            ],
        )
        nested = transformed["metadata"]["component"]["components"][0]
        self.assertEqual(nested["licenses"], [{"expression": "AGPL-3.0-or-later"}])
        self.assertEqual(
            nested["externalReferences"],
            [{"type": "vcs", "url": "https://github.com/greenbone/rust-gvm"}],
        )
        self.assertNotIn("compositions", transformed)

    def test_license_conclusion_is_disabled_by_default(self) -> None:
        document = json.loads(FIXTURE.read_text())

        transformed = transform_sbom(document, workspace_supplier="greenbone")

        self.assertEqual(
            transformed["metadata"]["component"]["licenses"],
            [{"expression": "AGPL-3.0-or-later"}],
        )

    def test_safe_single_allowed_cargo_identifier_becomes_declared_and_concluded(
        self,
    ) -> None:
        component = {
            "purl": "pkg:cargo/example@1.0.0?download_url=file://.",
            "licenses": [{"expression": "MIT"}],
        }

        conclude_allowed_cargo_license(component, {"MIT", "Apache-2.0"})

        self.assertEqual(
            component["licenses"],
            [
                {"license": {"id": "MIT", "acknowledgement": "declared"}},
                {"license": {"id": "MIT", "acknowledgement": "concluded"}},
            ],
        )

    def test_license_conclusion_requires_allowlist_policy(self) -> None:
        with self.assertRaisesRegex(ValueError, "requires identifiers"):
            transform_sbom(
                {"metadata": {}},
                workspace_supplier="greenbone",
                conclude_allowed_cargo_licenses=True,
            )

        with redirect_stderr(StringIO()), self.assertRaises(SystemExit):
            main(["--conclude-allowed-cargo-licenses", str(FIXTURE)])

    def test_loads_only_the_deny_policy_license_allowlist(self) -> None:
        temp_dir = Path(tempfile.mkdtemp(prefix="sbom-deny-policy-"))
        self.addCleanup(shutil.rmtree, temp_dir)
        policy = temp_dir / "deny.toml"
        policy.write_text(
            '[licenses]\nallow = ["MIT", "Apache-2.0"]\n[bans]\nmultiple-versions = "warn"\n'
        )

        self.assertEqual(
            load_allowed_spdx_identifiers(policy),
            frozenset({"MIT", "Apache-2.0"}),
        )

        policy.write_text('[licenses]\nallow = "MIT"\n')
        with self.assertRaisesRegex(ValueError, r"\[licenses\]\.allow"):
            load_allowed_spdx_identifiers(policy)

        # A missing policy must fail closed instead of silently enabling conclusions.
        with self.assertRaisesRegex(ValueError, "cannot load deny policy"):
            load_allowed_spdx_identifiers(temp_dir / "missing-deny.toml")

    def test_complex_non_cargo_unallowed_and_malformed_licenses_are_untouched(
        self,
    ) -> None:
        components = [
            {
                "purl": "pkg:cargo/composite@1.0.0",
                "licenses": [{"expression": "MIT OR Apache-2.0"}],
            },
            {
                "purl": "pkg:cargo/exception@1.0.0",
                "licenses": [{"expression": "GPL-2.0-only WITH Classpath-exception-2.0"}],
            },
            {
                "purl": "pkg:cargo/custom@1.0.0",
                "licenses": [{"expression": "LicenseRef-Proprietary"}],
            },
            {
                "purl": "pkg:generic/non-cargo@1.0.0",
                "licenses": [{"expression": "MIT"}],
            },
            {
                "purl": "pkg:cargo/not-allowed@1.0.0",
                "licenses": [{"expression": "BSD-3-Clause"}],
            },
            {
                "purl": "pkg:cargo/malformed@1.0.0",
                "licenses": [{"expression": "MIT", "unexpected": True}],
            },
        ]
        original = json.loads(json.dumps(components))

        for component in components:
            conclude_allowed_cargo_license(
                component,
                {
                    "MIT",
                    "MIT OR Apache-2.0",
                    "GPL-2.0-only WITH Classpath-exception-2.0",
                    "LicenseRef-Proprietary",
                },
            )

        self.assertEqual(components, original)

    def test_existing_conclusions_are_preserved_and_conversion_is_idempotent(self) -> None:
        existing = {
            "purl": "pkg:cargo/existing@1.0.0",
            "licenses": [
                {"license": {"id": "MIT", "acknowledgement": "declared"}},
                {
                    "license": {
                        "id": "Apache-2.0",
                        "acknowledgement": "concluded",
                    }
                },
            ],
        }
        original = json.loads(json.dumps(existing))
        conclude_allowed_cargo_license(existing, {"MIT", "Apache-2.0"})
        self.assertEqual(existing, original)

        converted = {
            "purl": "pkg:cargo/converted@1.0.0",
            "licenses": [{"expression": "MIT"}],
        }
        conclude_allowed_cargo_license(converted, {"MIT"})
        after_first = json.loads(json.dumps(converted))
        conclude_allowed_cargo_license(converted, {"MIT"})
        self.assertEqual(converted, after_first)

    def test_distribution_reference_requires_exact_registry_purl_and_encodes_url(
        self,
    ) -> None:
        exact = {
            "purl": "pkg:cargo/example%20crate@1.0.0%2Bbuild",
            "externalReferences": [],
        }
        ensure_cargo_distribution_reference(exact)
        ensure_cargo_distribution_reference(exact)
        self.assertEqual(
            exact["externalReferences"],
            [
                {
                    "type": "distribution",
                    "url": (
                        "https://crates.io/api/v1/crates/"
                        "example%20crate/1.0.0%2Bbuild/download"
                    ),
                }
            ],
        )

        ineligible = [
            "pkg:cargo/local@1.0.0?download_url=file://.",
            "pkg:cargo/qualified@1.0.0?repository_url=https://example.test",
            "pkg:cargo/fragmented@1.0.0#target",
            "pkg:npm/example@1.0.0",
            "not-a-purl",
        ]
        for purl in ineligible:
            with self.subTest(purl=purl):
                component = {"purl": purl}
                ensure_cargo_distribution_reference(component)
                self.assertNotIn("externalReferences", component)
                self.assertIsNone(cargo_download_url(purl))

        malformed_references = {
            "purl": "pkg:cargo/example@1.0.0",
            "externalReferences": "malformed",
        }
        ensure_cargo_distribution_reference(malformed_references)
        self.assertEqual(malformed_references["externalReferences"], "malformed")

    def test_transform_declares_complete_generated_dependency_graph(self) -> None:
        document = json.loads(FIXTURE.read_text())

        transformed = transform_sbom(
            document,
            workspace_supplier="clawosiris",
            declare_dependency_complete=True,
        )

        self.assertEqual(
            transformed["compositions"],
            [
                {
                    "aggregate": "complete",
                    "dependencies": [
                        "path+file:///tmp/rust-gvm-sbom-improve/crates/gvm-client#0.1.0",
                        "path+file:///tmp/rust-gvm-sbom-improve/crates/gvm-connection#0.1.0",
                    ],
                }
            ],
        )

    def test_completeness_merges_with_an_existing_scoped_declaration(self) -> None:
        document = {
            "dependencies": [{"ref": "component-a", "dependsOn": []}],
            "compositions": [
                None,
                {"aggregate": "incomplete"},
                {
                    "aggregate": "complete",
                    "dependencies": [None, "", 42, "component-existing"],
                },
            ],
        }

        ensure_dependency_completeness(document)

        self.assertEqual(
            document["compositions"][2]["dependencies"],
            ["component-existing", "component-a"],
        )

    def test_completeness_adds_scope_when_existing_complete_has_no_dependencies(self) -> None:
        document = {
            "dependencies": [{"ref": "component-a", "dependsOn": []}],
            "compositions": [{"aggregate": "complete", "assemblies": ["component-a"]}],
        }

        ensure_dependency_completeness(document)

        self.assertEqual(
            document["compositions"][1],
            {"aggregate": "complete", "dependencies": ["component-a"]},
        )

    def test_completeness_ignores_missing_or_unusable_dependency_graphs(self) -> None:
        documents = [
            {},
            {"dependencies": [None, {"ref": "", "dependsOn": []}]},
        ]

        for document in documents:
            with self.subTest(document=document):
                ensure_dependency_completeness(document)
                self.assertNotIn("compositions", document)

    def test_transform_preserves_valid_identity_and_skips_invalid_components(self) -> None:
        document = json.loads(FIXTURE.read_text())
        document["metadata"]["authors"] = [{"name": "Existing Author"}]
        document["metadata"]["supplier"] = {"name": "Existing Supplier"}
        document["components"].append(None)

        transformed = transform_sbom(document, workspace_supplier="clawosiris")

        self.assertEqual(
            transformed["metadata"]["authors"], [{"name": "Existing Author"}]
        )
        self.assertEqual(
            transformed["metadata"]["supplier"], {"name": "Existing Supplier"}
        )

    def test_transform_supports_missing_primary_component_and_non_vcs_references(self) -> None:
        without_primary = {
            "specVersion": "1.6",
            "metadata": {},
            "components": [{"name": "generic", "purl": "pkg:generic/example"}],
        }
        self.assertEqual(
            iter_components(without_primary),
            [{"name": "generic", "purl": "pkg:generic/example"}],
        )
        transformed = transform_sbom(without_primary, workspace_supplier="clawosiris")
        self.assertNotIn("supplier", transformed["components"][0])

        invalid_primary_metadata = {
            "metadata": {
                "component": {
                    "name": "generic",
                    "licenses": "invalid",
                    "supplier": {"name": "existing"},
                    "externalReferences": [None, {"type": "website"}],
                }
            }
        }
        transformed = transform_sbom(
            invalid_primary_metadata, workspace_supplier="clawosiris"
        )
        self.assertEqual(
            transformed["metadata"]["component"]["supplier"],
            {"name": "existing"},
        )

    def test_transform_rejects_non_object_metadata(self) -> None:
        with self.assertRaisesRegex(ValueError, "metadata must be a JSON object"):
            transform_sbom({"metadata": []}, workspace_supplier="clawosiris")

    def test_script_overwrites_input_file(self) -> None:
        temp_dir = Path(tempfile.mkdtemp(prefix="sbom-postprocess-"))
        self.addCleanup(shutil.rmtree, temp_dir)

        sbom_path = temp_dir / "input.cdx.json"
        sbom_path.write_text(FIXTURE.read_text())

        exit_code = main(
            [
                "--cargo-toml",
                str(ROOT / "Cargo.toml"),
                "--declare-dependency-complete",
                "--conclude-allowed-cargo-licenses",
                "--deny-policy",
                str(ROOT / "deny.toml"),
                str(sbom_path),
            ]
        )

        self.assertEqual(exit_code, 0)
        transformed = json.loads(sbom_path.read_text())
        self.assertEqual(transformed["metadata"]["licenses"][0]["license"]["id"], "CC0-1.0")
        self.assertEqual(transformed["compositions"][0]["aggregate"], "complete")
        self.assertEqual(
            transformed["metadata"]["component"]["licenses"][1]["license"][
                "acknowledgement"
            ],
            "concluded",
        )


if __name__ == "__main__":
    unittest.main()
