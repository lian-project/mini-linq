"""Repository-relative Cargo ownership shared by the architecture and release gates."""
from pathlib import Path


# Only direct crate children of these directories belong to the packaged core.
CORE_FOLDERS = ("languages", "passes", "runtime", "io", "testkit")
CORE_CRATES = frozenset(map(Path, (
    "foundation/cq-syntax", "compiler/cq-stage", "compiler/cq-pipeline",
    "planning/cq-planning", "backends/cpu/cq-sequence-pull",
    "distributions/mini-linq", "distributions/mini-linq-macros",
)))


def is_core(directory):
    return (len(directory.parts) == 2 and directory.parts[0] in CORE_FOLDERS
            or directory in CORE_CRATES)


def core_paths(root):
    for folder in CORE_FOLDERS:
        for manifest in (root / folder).glob("*/Cargo.toml"):
            yield manifest.parent.relative_to(root)
    yield from sorted(CORE_CRATES)


# Groups, not individual packages, own fixtures and sibling data files. Mixed
# layers (e.g. planning) contain both a packaged API and external consumers.
CONSUMER_GROUPS = frozenset(map(Path, (
    "frontends/datalog", "frontends/extensions",
    "backends/parallel", "backends/sequence-tasks", "backends/own-push", "planning/planners",
    "examples/composition", "examples/diverged-ra", "examples/inspection",
    "examples/own-dialect", "examples/stacked-ir",
    "extensions/rewrites", "extensions/sequence-rewrites", "extensions/join-filters",
    "conformance/sequence", "benchmarks/workloads",
    "applications/doop", "applications/polonius", "applications/ddisasm",
    "applications/ddisasm-full", "applications/codeql-blocks", "applications/oracle",
)))


def consumer_group(directory):
    """Return the root-owned group, excluding independent GPU workspaces."""
    parts = directory.parts
    group = Path(*parts[:2])
    if group not in CONSUMER_GROUPS:
        return None
    if len(parts) > 2 and parts[0] == "applications" and (
            parts[2] == "gpu" or parts[1:3] == ("doop", "srd-gpu")):
        return None
    return group
