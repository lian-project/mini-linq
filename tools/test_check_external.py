"""Relocation and escape regressions; the Cargo gate also builds the fixtures."""
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

import check_external as gate
from package_layout import core_paths


class FeatureClosureTests(unittest.TestCase):
    def test_transitive_siblings_inherited_core_and_layout(self):
        with tempfile.TemporaryDirectory() as tmp:
            consumer, closure = gate.copy_feature_closure(
                gate.ROOT / "tools/fixtures/external-siblings/consumer",
                Path(tmp), {"cq-storage": "0.1.0"})
            self.assertEqual(consumer, closure / "consumer")
            self.assertEqual({str(p.relative_to(closure)) for p in gate.manifests(closure)}, {
                "consumer/Cargo.toml", "support/Cargo.toml",
                "support/nested/Cargo.toml", "leaf/Cargo.toml"})
            for manifest in gate.manifests(closure):
                spec = gate.tomllib.loads(manifest.read_text())
                for _, value in gate.path_dependencies(spec):
                    path = (manifest.parent / value["path"]).resolve()
                    self.assertTrue(path.is_relative_to(closure))
                    self.assertTrue((path / "Cargo.toml").is_file())
            nested = gate.tomllib.loads((closure / "support/nested/Cargo.toml").read_text())
            self.assertEqual(nested["dependencies"]["cq-storage"], {"version": "=0.1.0"})

    def test_absolute_sibling_is_relocated(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            consumer = root / "sources/consumer"
            sibling = root / "sources/sibling"
            for path in (consumer, sibling):
                path.mkdir(parents=True)
                (path / "src").mkdir()
                (path / "src/lib.rs").write_text("")
            gate.write_manifest(sibling / "Cargo.toml", {
                "package": {"name": "sibling", "version": "0.1.0"}, "workspace": {}})
            gate.write_manifest(consumer / "Cargo.toml", {
                "package": {"name": "consumer", "version": "0.1.0"}, "workspace": {},
                "target": {"cfg(unix)": {"build-dependencies": {
                    "sibling": {"path": str(sibling)}}}},
                "patch": {"crates-io": {"core-alias": {
                    "package": "cq-storage", "path": "../../checkout/runtime/cq-storage"}}}})
            destination, closure = gate.copy_feature_closure(consumer, root / "copy", {"cq-storage": "0.1.0"})
            spec = gate.tomllib.loads((destination / "Cargo.toml").read_text())
            dependency = spec["target"]["cfg(unix)"]["build-dependencies"]["sibling"]
            self.assertEqual(dependency["path"], "../sibling")
            self.assertTrue((closure / "sibling/Cargo.toml").is_file())
            self.assertFalse(spec["patch"]["crates-io"])

    def test_symlinked_output_directory_is_not_a_closure_escape(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            consumer = root / "sources/consumer"
            consumer.mkdir(parents=True)
            gate.write_manifest(consumer / "Cargo.toml", {
                "package": {"name": "consumer", "version": "0.1.0"}, "workspace": {}})
            actual = root / "actual-output"
            actual.mkdir()
            alias = root / "aliased-output"
            alias.symlink_to(actual, target_is_directory=True)
            destination, closure = gate.copy_feature_closure(consumer, alias, {})
            manifest = (destination / "Cargo.toml").resolve()
            self.assertTrue(manifest.is_relative_to(closure))
            self.assertEqual(closure, actual.resolve() / "features")

    def test_dependency_escape_is_rejected_before_cargo(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            consumer = root / "sources/consumer"
            consumer.mkdir(parents=True)
            outside = root / "outside"
            outside.mkdir()
            gate.write_manifest(outside / "Cargo.toml", {
                "package": {"name": "escape", "version": "0.1.0"}})
            gate.write_manifest(consumer / "Cargo.toml", {
                "package": {"name": "consumer", "version": "0.1.0"}, "workspace": {},
                "dependencies": {"escape": {"path": "../../outside", "optional": True}}})
            with self.assertRaises(RuntimeError):
                gate.copy_feature_closure(consumer, root / "copy", {})

    def test_packaging_preserves_root_lock_before_offline_resolution(self):
        class PackagingReached(Exception):
            pass

        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "checkout"
            root.mkdir()
            gate.write_manifest(root / "Cargo.toml", {
                "workspace": {"package": {}, "dependencies": {}}})
            gate.write_manifest(root / "rust-toolchain.toml", {
                "toolchain": {"channel": "stable"}})
            locked = 'version = 4\n\n[[package]]\nname = "zip"\nversion = "6.0.0"\n'
            (root / "Cargo.lock").write_text(locked)
            destination = Path(tmp) / "packaged"
            destination.mkdir()

            def run(command, cwd, log, env=None):
                if command[1] == "vendor":
                    Path(command[-1]).mkdir()
                elif command[1] == "package":
                    self.assertIn("--offline", command)
                    self.assertEqual((cwd / "Cargo.lock").read_text(), locked)
                    raise PackagingReached
                else:
                    self.fail(f"unexpected command: {command}")

            with patch.object(gate, "ROOT", root), \
                    patch.object(gate.subprocess, "check_output", return_value=b'{"packages": []}'), \
                    patch.object(gate, "run", side_effect=run), \
                    self.assertRaises(PackagingReached):
                gate.package_core(destination, Path(tmp) / "package.log")


class ConsolidatedClosureTests(unittest.TestCase):
    def setUp(self):
        self.temporary = tempfile.TemporaryDirectory()
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name) / "checkout"
        self.root.mkdir()
        self.output = Path(self.temporary.name) / "outside"
        self.root_patch = patch.object(gate, "ROOT", self.root)
        self.root_patch.start()
        self.addCleanup(self.root_patch.stop)

    def manifest(self, path, spec):
        manifest = self.root / path / "Cargo.toml"
        manifest.parent.mkdir(parents=True, exist_ok=True)
        gate.write_manifest(manifest, spec)
        return manifest

    def test_directory_group_materializes_inheritance_and_retains_sibling_assets(self):
        self.manifest(".", {"workspace": {
            "members": ["frontends/extensions/app", "extensions/rewrites/support", "runtime/cq-storage"],
            "package": {"version": "0.2.0", "edition": "2024", "rust-version": "1.85.1", "license": "MIT"},
            "dependencies": {
                "support-alias": {"package": "support", "path": "extensions/rewrites/support", "features": ["base"], "default-features": False},
                "core-alias": {"package": "cq-storage", "path": "runtime/cq-storage"},
                "unused": {"path": "benchmarks/not-copied"}},
            "lints": {"rust": {"unsafe_code": "forbid"}}}})
        self.manifest("frontends/extensions/app", {
            "package": {"name": "app", "workspace": "../../..", "version": {"workspace": True}, "edition": {"workspace": True}, "rust-version": {"workspace": True}, "license": {"workspace": True}},
            "target": {"cfg(unix)": {"build-dependencies": {
                "support-alias": {"workspace": True, "features": ["extra"], "optional": True}}}},
            "lints": {"workspace": True}})
        self.manifest("extensions/rewrites/support", {
            "package": {"name": "support", "version": {"workspace": True}},
            "dependencies": {"core-alias": {"workspace": True, "features": ["counters"]}}})
        self.manifest("runtime/cq-storage", {"package": {"name": "cq-storage", "version": "0.1.0"}})
        golden = self.root / "extensions/rewrites/golden/expected.csv"
        golden.parent.mkdir()
        golden.write_text("1,2\n")
        self.assertEqual(gate.feature_groups(), [self.root / "extensions/rewrites", self.root / "frontends/extensions"])
        destination, closure = gate.copy_feature_closure(self.root / "frontends/extensions", self.output, {"cq-storage": "0.1.0"})
        root = gate.tomllib.loads((destination / "Cargo.toml").read_text())
        self.assertEqual(root["workspace"], {"members": ["app"], "resolver": "3"})
        app = gate.tomllib.loads((destination / "app/Cargo.toml").read_text())
        self.assertEqual(app["package"], {"name": "app", "version": "0.2.0", "edition": "2024", "rust-version": "1.85.1", "license": "MIT"})
        self.assertEqual(app["lints"], {"rust": {"unsafe_code": "forbid"}})
        dep = app["target"]["cfg(unix)"]["build-dependencies"]["support-alias"]
        self.assertEqual(dep, {"package": "support", "path": "../../../extensions/rewrites/support", "features": ["base", "extra"], "default-features": False, "optional": True})
        sibling = gate.tomllib.loads((closure / "extensions/rewrites/support/Cargo.toml").read_text())
        self.assertEqual(sibling["dependencies"]["core-alias"], {"package": "cq-storage", "version": "=0.1.0", "features": ["counters"]})
        sibling_root = gate.tomllib.loads((closure / "extensions/rewrites/Cargo.toml").read_text())
        self.assertEqual(sibling_root["workspace"]["members"], ["support"])
        self.assertNotIn("workspace", sibling)
        self.assertEqual((closure / "extensions/rewrites/golden/expected.csv").read_text(), "1,2\n")
        for manifest in gate.manifests(closure):
            text = manifest.read_text()
            self.assertNotIn(str(self.root), text)
            self.assertNotIn("runtime/cq-storage", text)
            self.assertNotIn("benchmarks", text)
        self.assertEqual({str(p.relative_to(closure)) for p in gate.manifests(closure)}, {
            "frontends/extensions/Cargo.toml", "frontends/extensions/app/Cargo.toml",
            "extensions/rewrites/Cargo.toml", "extensions/rewrites/support/Cargo.toml"})

    def test_inherited_nonconsumer_path_is_rejected(self):
        self.manifest("examples/composition", {"package": {"name": "app", "version": "0.1.0"}, "dev-dependencies": {"escape": {"workspace": True}}})
        for path in ("benchmarks/storage", "backends/gpu", "applications/tpch/gpu", "compiler/cq-stage"):
            self.manifest(".", {"workspace": {"dependencies": {"escape": {"path": path}}}})
            self.manifest(path, {"package": {"name": "escape", "version": "0.1.0"}})
            with self.subTest(path=path), self.assertRaisesRegex(RuntimeError, "escapes feature siblings"):
                gate.copy_feature_closure(self.root / "examples/composition", self.output, {})

    def test_inherited_package_files_are_copied_not_linked_to_root(self):
        self.manifest(".", {"workspace": {"package": {"readme": "README.txt", "license-file": "LICENSE"}}})
        (self.root / "README.txt").write_text("consumer readme")
        (self.root / "LICENSE").write_text("consumer license")
        self.manifest("examples/composition", {"package": {"name": "app", "version": "0.1.0", "readme": {"workspace": True}, "license-file": {"workspace": True}}})
        destination, _ = gate.copy_feature_closure(self.root / "examples/composition", self.output, {})
        package = gate.tomllib.loads((destination / "Cargo.toml").read_text())["package"]
        self.assertEqual((destination / package["readme"]).read_text(), "consumer readme")
        self.assertEqual((destination / package["license-file"]).read_text(), "consumer license")

    def test_directory_groups_remain_selectable_without_virtual_manifests(self):
        for path in ("frontends/extensions/print", "frontends/extensions/support", "benchmarks/workloads",
                     "extensions/rewrites/passes", "planning/planners/model", "backends/sequence-tasks/macros",
                     "planning/cq-planning", "backends/cpu/cq-sequence-pull", "benchmarks/storage",
                     "conformance/gpu/fuzz", "applications/tpch/gpu", "backends/gpu", "backends/metal",
                     "benchmarks/gpu/runner", "experiments/join-lab"):
            self.manifest(path, {"package": {"name": path.rsplit("/", 1)[-1], "version": "0.1.0"}})
        self.assertEqual([str(path.relative_to(self.root)) for path in gate.feature_groups()], [
            "backends/sequence-tasks", "benchmarks/workloads", "extensions/rewrites",
            "frontends/extensions", "planning/planners"])

    def test_backend_closure_prunes_device_siblings_and_generated_packages(self):
        self.manifest(".", {"workspace": {}})
        self.manifest("backends/sequence-tasks/macros", {"package": {"name": "macros", "version": "0.1.0"}})
        for name in ("gpu", "metal", "sequence-tasks/target/generated", "sequence-tasks/vendor/kernel"):
            self.manifest(f"backends/{name}", {"package": {"name": "kernel", "version": "0.1.0"}})
        destination, _ = gate.copy_feature_closure(self.root / "backends/sequence-tasks", self.output, {})
        self.assertEqual(gate.tomllib.loads((destination / "Cargo.toml").read_text())["workspace"]["members"], ["macros"])
        for name in ("gpu", "metal", "sequence-tasks/target", "sequence-tasks/vendor"):
            self.assertFalse((destination.parent / name).exists())

    def test_transitive_rewrite_test_inputs_travel_without_core_crates(self):
        self.manifest(".", {"workspace": {}})
        self.manifest("extensions/rewrites/passes", {"package": {"name": "rewrites", "version": "0.1.0"}})
        self.manifest("examples/composition", {"package": {"name": "example", "version": "0.1.0"},
                      "dependencies": {"rewrites": {"path": "../../extensions/rewrites/passes"}}})
        self.manifest("distributions/mini-linq", {"package": {"name": "mini-linq", "version": "0.1.0"}})
        support = Path("distributions/mini-linq/tests/stage_support")
        (self.root / support).mkdir(parents=True)
        for name in ("mod.rs", "mutants.rs", "unrelated.txt"):
            (self.root / support / name).write_text(name)
        _, closure = gate.copy_feature_closure(self.root / "examples/composition", self.output, {})
        for name in ("mod.rs", "mutants.rs"):
            self.assertEqual((closure / support / name).read_text(), name)
        self.assertFalse((closure / support / "unrelated.txt").exists())
        self.assertEqual(gate.manifests(closure / "distributions"), [])


class PackagedIsolationTests(unittest.TestCase):
    def test_nested_consumer_language_pass_and_facade_are_not_core(self):
        paths = [
            "languages/cq-lang-ra/Cargo.toml",
            "passes/cq-order/Cargo.toml",
            "io/cq-load/Cargo.toml",
            "io/cq-io-macros/Cargo.toml",
            "foundation/cq-syntax/Cargo.toml",
            "compiler/cq-stage/Cargo.toml",
            "compiler/cq-pipeline/Cargo.toml",
            "planning/cq-planning/Cargo.toml",
            "distributions/mini-linq/Cargo.toml",
            "distributions/mini-linq-macros/Cargo.toml",
            "backends/cpu/cq-sequence-pull/Cargo.toml",
            "testkit/cq-workload-macros/Cargo.toml",
        ]
        consumers = [
            "frontends/extensions/languages/aggregate/Cargo.toml",
            "frontends/extensions/passes/schedule/Cargo.toml",
            "frontends/extensions/facade/macros/Cargo.toml",
            "backends/sequence-tasks/Cargo.toml",
            "backends/gpu/Cargo.toml",
            "planning/planners/Cargo.toml",
            "planning/planners/model/Cargo.toml",
            "benchmarks/storage/Cargo.toml",
        ]
        packages = [{"manifest_path": str(gate.ROOT / path)} for path in paths + consumers]
        self.assertEqual(gate.core_packages(packages), packages[:len(paths)])

    def test_packaging_workspace_drops_every_uncopied_local_dependency(self):
        packages = [{"manifest_path": str(gate.ROOT / "runtime/cq-storage/Cargo.toml")}]
        dependencies = {
            "storage-alias": {"package": "cq-storage", "path": "runtime/cq-storage"},
            "consumer": {"path": "benchmarks/workloads"},
            "misleading-core-alias": {"package": "cq-storage", "path": "backends/sequence-tasks"},
            "syn": "2",
            "quote": {"version": "1"},
        }
        filtered = gate.packaging_dependencies(dependencies, packages)
        self.assertEqual(set(filtered), {"storage-alias", "syn", "quote"})
        filtered["storage-alias"]["version"] = "0.1.0"
        self.assertNotIn("version", dependencies["storage-alias"])

    def test_existing_positive_and_negative_fixture_topologies_are_preserved(self):
        names = {path.name: "0.1.0" for path in core_paths(gate.ROOT)}
        for fixture in ("external", "in-tree-only"):
            with self.subTest(fixture=fixture), tempfile.TemporaryDirectory() as tmp:
                source = gate.ROOT / "tools/fixtures" / fixture
                destination, closure = gate.copy_feature_closure(source, Path(tmp), names)
                original = gate.tomllib.loads((source / "Cargo.toml").read_text())
                copied = gate.tomllib.loads((destination / "Cargo.toml").read_text())
                self.assertEqual(copied["workspace"], original["workspace"])
                self.assertEqual((destination / "src/lib.rs").read_text(), (source / "src/lib.rs").read_text())
                if fixture == "in-tree-only":
                    self.assertFalse((destination / "src/../../../../Cargo.toml").resolve().exists())
                for manifest in gate.manifests(closure):
                    for package, dependency in gate.path_dependencies(gate.tomllib.loads(manifest.read_text())):
                        self.assertNotIn(package, names)
                        self.assertTrue((manifest.parent / dependency["path"]).resolve().is_relative_to(closure))

    def test_metadata_rejects_checkout_and_nonpackaged_core(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp) / "checkout"
            root.mkdir()
            gate.write_manifest(root / "Cargo.toml", {"workspace": {}})
            gate.write_manifest(root / "rust-toolchain.toml", {"toolchain": {"channel": "stable"}})
            feature = root / "examples/composition"
            feature.mkdir(parents=True)
            gate.write_manifest(feature / "Cargo.toml", {"package": {"name": "app", "version": "0.1.0"}})
            vendor = Path(tmp) / "vendor"
            cases = [
                (root / "runtime/core/Cargo.toml", None, "in-tree crate"),
                (Path(tmp) / "uncopied/core/Cargo.toml", None, "escaped copied closure"),
                (vendor / "wrong-core/Cargo.toml", "registry+example", "did not resolve from packaged source"),
            ]
            for index, (manifest, source, message) in enumerate(cases):
                metadata = {"packages": [{"name": "core", "manifest_path": str(manifest), "source": source}]}
                with self.subTest(case=message), patch.object(gate, "ROOT", root), \
                        patch.object(gate.subprocess, "check_output", return_value=gate.json.dumps(metadata).encode()), \
                        patch.object(gate, "run") as run, self.assertRaises(RuntimeError):
                    gate.test_feature(feature, Path(tmp) / f"copy-{index}", {"core": "0.1.0"}, vendor,
                                      Path(tmp) / "external.log", Path(tmp) / "target")
                run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
