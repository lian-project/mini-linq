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
    "frontends/extensions", "backends/sequence-tasks", "backends/own-push", "planning/planners",
    "examples/composition", "examples/diverged-ra", "examples/inspection",
    "examples/own-dialect", "examples/stacked-ir",
    "extensions/rewrites", "extensions/sequence-rewrites", "extensions/join-filters",
    "conformance/sequence", "benchmarks/workloads",
)))


def consumer_group(directory):
    """Return the root-owned group, never a neighboring device workspace."""
    group = Path(*directory.parts[:2])
    return group if group in CONSUMER_GROUPS else None
