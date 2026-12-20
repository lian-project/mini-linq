#!/usr/bin/env python3
"""Check active compiler dependencies, source isolation and real macro boundaries.

The optional --planner-inventory report describes portable registrations,
reviewed public operations and stock policy boundaries. It is not dispatch.
Production isolation, macro resolution and semantic consumers are separate
gates. Package counts and test-only dependencies are not proofs of compiler
architecture.

Features share the root workspace and lockfile, but remain consumers outside
the closed compiler dependency layers. Workspace membership grants no edges.
"""
from __future__ import annotations

import argparse
from fnmatch import fnmatch
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
try:
    import tomllib
except ModuleNotFoundError:
    import tomli as tomllib

from package_layout import CONSUMER_GROUPS, consumer_group, core_paths

ROOT = Path(__file__).resolve().parents[1]


def check_feature_ownership(data):
    """Features share root membership and resolution, not a compiler layer."""
    members = {Path(package["manifest_path"]).resolve()
               for package in data["packages"]
               if package["id"] in data["workspace_members"]}
    errors = []
    count = 0
    if Path(data["workspace_root"]).resolve() != ROOT.resolve():
        errors.append("feature ownership metadata did not resolve the root workspace")
    for manifest in feature_files("Cargo.toml", {"target", ".git", "vendor"}):
        spec = tomllib.loads(manifest.read_text())
        if "workspace" in spec:
            errors.append(f"{manifest.relative_to(ROOT)}: nested feature workspace")
        if "package" in spec:
            count += 1
            if manifest.resolve() not in members:
                errors.append(f"{manifest.relative_to(ROOT)}: feature is not a root workspace member")
            explicit = spec["package"].get("workspace")
            if explicit and (manifest.parent / explicit).resolve() != ROOT.resolve():
                errors.append(f"{manifest.relative_to(ROOT)}: feature names another workspace")
    for lock in feature_files("Cargo.lock", {"target", ".git", "vendor"}):
        errors.append(f"{lock.relative_to(ROOT)}: feature must use root Cargo.lock")
    for config in feature_files("config*", {"target", ".git", "vendor"}):
        if config.parent.name == ".cargo" and config.name in {"config", "config.toml"}:
            if "target-dir" in tomllib.loads(config.read_text()).get("build", {}):
                errors.append(f"{config.relative_to(ROOT)}: feature overrides root target directory")
    if errors:
        raise ValueError("\n".join(errors))
    print(f"PASS: {count} features share root workspace and lock ownership", flush=True)


PATHS = {path.name: path for path in core_paths(ROOT)}


def inventory(*folders):
    return {name: path for name, path in PATHS.items() if path.parts[0] in folders}


FOUNDATION = inventory("foundation")
LANGUAGES = inventory("languages")
FAMILIES = inventory("passes", "backends")
RUNTIME = inventory("runtime")
ASSEMBLIES = inventory("compiler", "planning", "distributions")
IO = inventory("io")
TESTKIT = inventory("testkit")
CORE = FOUNDATION | LANGUAGES | FAMILIES | RUNTIME | ASSEMBLIES
COMPILER = FOUNDATION | LANGUAGES | FAMILIES | ASSEMBLIES
DISTRIBUTION = Path("distributions/mini-linq")
# The crate declares the languages its pass transforms, not an arbitrary allowlist.
EDGES = {}
for name, path in FAMILIES.items():
    spec = tomllib.loads((ROOT / path / "Cargo.toml").read_text())["package"]["metadata"]["cq"]
    EDGES[name] = spec


def feature_files(pattern, excluded):
    # Prune ignored build trees before walking them, preserving the same file set.
    for group in sorted(CONSUMER_GROUPS):
        for directory, children, files in os.walk(ROOT / group):
            children[:] = [name for name in children if name not in excluded]
            for name in files:
                if fnmatch(name, pattern):
                    yield Path(directory) / name


# Consumer identity comes from package manifests, never workspace membership.
FEATURE_NAMES = {spec["package"]["name"]
    for p in feature_files("Cargo.toml", {"target", ".git", "vendor"})
    if "package" in (spec := tomllib.loads(p.read_text()))}
FEATURE_PATH = re.compile(r"(?:features|extensions|workloads|"
                          + "|".join(re.escape(str(group)) for group in CONSUMER_GROUPS) + r")/")

def toml(value):
    if isinstance(value, bool): return str(value).lower()
    if isinstance(value, str): return json.dumps(value)
    if isinstance(value, list): return "[" + ", ".join(map(toml, value)) + "]"
    if isinstance(value, dict): return "{ " + ", ".join(f"{k} = {toml(v)}" for k, v in value.items()) + " }"
    return str(value)


def metadata():
    return json.loads(subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--format-version=1", "--locked"], cwd=ROOT, text=True))


def production(package):
    return [d for d in package["dependencies"] if d["kind"] != "dev"]


def mask_rust(source):
    return re.sub(r'//[^\n]*|/\*.*?\*/|r(#+)".*?"\1|"(?:\\.|[^"\\])*"',
                  lambda m: " " * len(m.group()), source, flags=re.S)


def reviewed_operations(package):
    """Public free functions, traits and enum vocabularies from check_public_api.py."""
    result = {"functions": [], "traits": [], "enums": {}}
    with (ROOT / "tools/public-api" / f"{package}.txt").open() as signatures:
        for line in signatures:
            path, signature = line.split("\t", 1)
            if "<" in path:  # impls, including derived methods
                continue
            name = path.split("::", 1)[1]
            item = json.loads(signature)
            if "enum" in item:
                variants = item["enum"]["variants"]
                result["enums"][name] = [variant.rsplit("::", 1)[1] for variant in variants]
            elif "function" in item:
                result["functions"].append(name)
            elif "trait" in item:
                result["traits"].append(name)
    return result


def registrations(source, pattern, label):
    """Read a declaration's payload, ignoring whitespace, comments and quoted examples."""
    matches = list(re.finditer(pattern, mask_rust(source), flags=re.S))
    if len(matches) != 1:
        raise ValueError(f"expected one {label} registration, found {len(matches)}")
    start, end = matches[0].span(1)
    return source[start:end]


def registered_names(source, pattern, label):
    names = re.findall(pattern, mask_rust(source))
    if not names or len(set(names)) != len(names):
        raise ValueError(f"empty or duplicate {label} registrations")
    return names


def planner_inventory(data):
    """Describe the portable workspace, not test drivers or nested device workspaces."""
    packages = check(data, announce=False)

    def source(package, module="lib.rs"):
        directory = Path(packages[package]["manifest_path"]).parent
        return (directory / "src" / module).read_text()

    def providers(package, pattern, module="lib.rs"):
        body = registrations(source(package, module), pattern, package)
        # These declarations are arrays of plain token strings. Reject expressions
        # rather than silently reporting the string literals inside them.
        values = tomllib.loads("tokens = [" + re.sub(r"//[^\n]*|/\*.*?\*/", "", body, flags=re.S) + "]")["tokens"]
        if not values or len(set(values)) != len(values) or not all(isinstance(v, str) for v in values):
            raise ValueError(f"invalid provider tokens: {package}")
        return values

    def defaults(pattern, label):
        body = registrations(source("mini-linq-macros"), pattern + r"\s*pipeline\s*\{([^{}]*)\}", label)
        phases = []
        for declaration in mask_rust(body).split(";"):
            if declaration.strip():
                phase, path = declaration.split("=", 1)
                phases.append({"phase": phase.strip(), "pass": "".join(path.split())})
        return phases

    # Metadata declares edges, not whether they are active in a given route.
    edges = {name: p["metadata"]["cq"] for name, p in packages.items()
             if "cq" in (p["metadata"] or {}) and name not in LANGUAGES}
    adapters = {}
    for name, package in packages.items():
        if not any("proc-macro" in t["kind"] for t in package["targets"]) or "test-" in name:
            continue
        path = Path(package["manifest_path"]).parent.relative_to(ROOT)
        if not path.parts or path.parts[0] not in {"distributions", "planning", "extensions", "frontends", "backends"}:
            continue
        # Rewrites are generated by registry macros rather than literal fn items.
        if name not in {"cq-rewrites", "cq-sequence-rewrites"}:
            adapters[name] = registered_names(source(name), r"#\s*\[\s*proc_macro\s*\]\s*pub\s+fn\s+(\w+)", name)

    registry = source("cq-rewrite-passes", "registry.rs")
    rewrites = {}
    for phase in ("physical", "structures"):
        body = registrations(registry, rf"macro_rules!\s*{phase}_registry\b.*?\$callback!\s*\{{([^{{}}]*)\}}", phase)
        rewrites[phase] = registered_names(body, r"(\w+)\s*=>\s*\$crate\s*::", phase)
    rewrites["sequence"] = registered_names(source("cq-sequence-rewrites"),
        r"\bsequence_rewrite\s*!\s*\(\s*(\w+)\s*(?:=>\s*\w+\s*)?,", "sequence")
    planners = registrations(source("cq-planners-plan"), r"\bconst\s+ALL\s*:[^=]+=\s*\[([^\]]*)\]", "Planner::ALL")
    policies = registered_names(planners, r"\bSelf\s*::\s*(\w+)", "Planner::ALL")
    target = registrations(source("cq-cost-model", "record.rs"), r"\benum\s+Target\s*\{([^{}]+)\}", "record::Target")
    targets = [item.strip() for item in mask_rust(target).split(",") if item.strip()]
    catalog = {
        "base": providers("cq-lang-structures", r"\bconst\s+TOKENS\s*:[^=]+=\s*\[([^\]]*)\]", "provider/base.rs"),
        "pull": providers("cq-sequence-pull", r"\bfor\s+token\s+in\s*\[([^\]]*)\]"),
        "tasks_sharded_inner": providers("cq-sequence-tasks", r"\bfor\s+inner\s+in\s*\[([^\]]*)\]"),
    }
    owners = set(edges) | set(adapters) | set(PLANNER_POLICIES) | {"cq-rewrites", "cq-planners", "mini-linq"}
    return {
        "scope": "portable root workspace; excludes test drivers, examples and device workspaces",
        "packages": {name: {
            "path": str(Path(packages[name]["manifest_path"]).parent.relative_to(ROOT)),
            "production_dependencies": sorted(d["name"] for d in production(packages[name]) if d["name"] in packages),
        } for name in sorted(owners)},
        "pass_edges": edges,
        "reviewed_operations": {name: reviewed_operations(name)
            for name in sorted(set(FAMILIES) | set(LANGUAGES) | {"cq-planning", "cq-stage", "cq-pipeline"})},
        "defaults": {
            "cq": defaults(r"\bfn\s+defaults\s*\(\s*\)\s*->\s*Configuration\s*\{\s*syn::parse_quote!\s*\{", "CQ"),
            "sequence": defaults(r"\blet\s+defaults\s*=\s*syn::parse_quote!\s*\(", "Sequence"),
        },
        "proc_macros": adapters,
        "planner_variants": policies,
        "rewrite_macros": rewrites,
        "provider_tokens": catalog,
        "record_targets": targets,
        "policy_boundaries": PLANNER_POLICIES,
    }


# Interpretation of the declarations above, not an allowlist. A public entry
# point alone does not establish that its implementation can be replaced.
PLANNER_POLICIES = {
    "cq-stage": {
        "public": ["Language", "Annotation", "Pipeline", "Invocation", "route::Route", "route::Choice",
                   "pass_with_planning", "rewrite_with_planning", "planning::resolve_sites"],
        "fixed": "Checked context, output-consumer and reads/steps envelopes; route signatures are trusted.",
    },
    "cq-pipeline": {
        "public": ["Configuration::resolve", "Configuration::resolve_sequence", "Configuration::resolve_observed"],
        "fixed": "Named phase order and observation boundaries; authored planning or realization advice suppresses implicit decomposition. Ordered queues have no defaults.",
    },
    "mini-linq-macros": {
        "public": ["compile", "plan", "plan_sequential"],
        "fixed": "VO observation only for the omitted plan; plan dispatch recognizes CQ options and preserve_order. Default grading and translation use Pull.",
    },
    "cq-planning": {
        "public": ["prefix_valuation", "compile_prefix_with_steps", "first_reads"],
        "fixed": "Explicit order, else declared-evidence functional root and lookup/expand, else Prefix(Connected)/AtomAtATime. Masks unless no_reduce; explicit reduction advice after.",
    },
    "cq-order": {
        "public": ["compile_explicit", "check_advice", "compile_unrestricted", "restrict", "access::attach"],
        "fixed": "Heuristic, Ranking and Split select built-in orders. Readiness, block placement, predicate restriction and searched-field selection are not callbacks.",
    },
    "cq-reduce": {
        "public": ["compile", "check", "outer", "rooted", "partial_reducer_edges", "block_cuts", "semijoin"],
        "fixed": "Closed Reductions modes; None in Options::default, Masks in the facade. VO checks obligations independently.",
    },
    "cq-relational-lowering": {
        "public": ["Checked::new", "lower", "Steps", "check"],
        "fixed": "Realizes recorded restrictions, reductions and partial reads; the Steps correspondence maps names to VO positions.",
    },
    "cq-ra-rewrites": {
        "public": ["eliminate_redundant_semijoins", "eliminate_implied_joins_and_semijoins"],
        "fixed": "Exact lineage absorption and dead expansion elimination are opt-in after lowering.",
    },
    "cq-index-policy": {
        "public": ["compile", "check"],
        "fixed": "Distinct keyed demands receive first-use names; representation and retention are later decisions.",
    },
    "cq-physical-lowering": {
        "public": ["compile_with", "context", "erase", "check"],
        "fixed": "Probe first, eager membership, retention, fusion and canonicalization are chosen inside lowering, replaceable at lower or physical.",
    },
    "cq-structure-selection": {
        "public": ["compile_with_consumer", "retype", "materialize_base_relations", "check"],
        "fixed": "Native host declarations precede fallback. Built-in trie, hash, ordered, dense membership and dedup selection use base provider tokens.",
    },
    "cq-represent": {
        "public": ["compile_with", "check"],
        "fixed": "Default leaves tuple carriers unchanged; positions selects eligible scan chains.",
    },
    "cq-vectorize": {
        "public": ["compile_with", "check"],
        "fixed": "Eligible built probes use 128-row lookahead; batch(N) enables additional total scan vectorization.",
    },
    "cq-sequence-lowering": {
        "public": ["compile", "check"],
        "fixed": "One part, Physical stores and final count store; membership compacts, payload lookups flatten.",
    },
    "cq-physical-realization": {
        "public": ["sources_with", "RowEmitter", "CanonTarget"],
        "fixed": "Private printer behind row adapters; CanonTarget has sequential and parallel canonicalization only.",
    },
    "cq-print": {
        "public": ["Context", "Repr", "access::Access"],
        "fixed": "Provider construction and Rust layout are implemented in shared printing helpers, not scheduling callbacks.",
    },
    "cq-sequence-pull": {
        "public": ["machine", "catalog", "translate_with", "translate_profile_with"],
        "fixed": "Host-only machine; post-constructor hooks augment the built-in iterator fold.",
    },
    "cq-sequence-tasks": {
        "public": ["machine_with", "catalog", "select_providers", "translate_with"],
        "fixed": "Shareable providers and partition thresholds are target policy. Default width 64, routing threshold 65536, cache threshold 6291456.",
    },
    "cq-planners-plan": {
        "public": ["Planner::ALL", "compile_valuation", "compile_with_steps", "check_valuation", "check"],
        "fixed": "Closed optional planner grammar, default SourceOrderAtomAtATime; PredicateTransfer/Hypergraph eliminate redundant semijoins, LookupExpand eliminates implied joins and semijoins.",
    },
    "cq-rewrite-passes": {
        "public": ["physical_registry!", "structures_registry!", "invoke_physical", "invoke_structures"],
        "fixed": "Library dispatch accepts bare or cq_rewrites-qualified names only; the macro queue accepts arbitrary paths.",
    },
    "cq-sequence-plan": {
        "public": ["Planner", "Advice::apply", "decompose_with_key_partitions", "select_from_catalog", "cost"],
        "fixed": "Closed replay advice. Built-in candidate geometry, placement, witness scheduling and symbolic work/span ranking are internal to decompose.",
    },
    "cq-lang-sequence": {
        "public": ["Machine", "Catalog::register", "check_grading", "check_rewrite"],
        "fixed": "Root level host; first covering catalog entry wins. Tasks extends Pull with shared levels, sharded_index and sharded inner tokens.",
    },
    "cq-cost-model": {
        "public": ["Model::optimize", "Orders::recommend", "OrderDecision", "Proposals::witness",
                   "OrderDecision::provide", "ProjectionRequest::offer", "OrderProjection", "Proposals::projection",
                   "variables::Decided", "Proposals::realization",
                   "rank::Pricing::with_cardinality", "rank::Pricing::with_cost", "rank::Pricing::independent",
                   "enumerate::Strategy", "enumerate::Visitor", "enumerate::Traversal::depth_first",
                   "Optimizer::with_priority", "Optimizer::with_adoption", "optimizer::Adoption",
                   "variables::Planner", "estimate::synthesize", "inferred::Inferred", "skew::cut",
                   "factorized_storage::analyze", "bounds::BoundModel::cost"],
        "fixed": "Dataset::validate_context checks record target names. Closed place/lookup/bind moves and certificates. Pricing::is_stock controls memo history, demand tracking, missing-step diagnostics and prediction provenance. Order projections require the selected valuation; realization checks Decided against replay.",
        "default": "variables::measured before Dynamic search, stock containment and maintenance prices, expensive_first sharing, Robust adoption (MARGIN/ROBUST); Optimizer::new instead uses Minimum.",
        "search": "Space defaults to Rows and one phased occurrence. Dynamic switches to greedy after its state budget; custom Visitors can prune the checked traversal but not add moves.",
        "analysis": "Independent pricing can bypass stock measurements. Structural bounds, history synthesis, variable order, skew cuts, keyed pressure and factorized storage are distinct analyses.",
    },
}


def recomputing_checks(source):
    """Inspect balanced check bodies after masking Rust comments and strings."""
    masked = mask_rust(source)
    for match in re.finditer(r"\bpub\s+fn\s+check\s*\(", masked):
        start = masked.index("{", match.end())
        depth, end = 1, start + 1
        while depth and end < len(masked):
            depth += (masked[end] == "{") - (masked[end] == "}")
            end += 1
        if re.search(r"\bcompile\s*\(", masked[start:end]):
            yield source.count("\n", 0, match.start()) + 1


def check_independent_relations():
    assert list(recomputing_checks('pub fn check() { if true { compile(s); } }')) == [1]
    assert not list(recomputing_checks('pub fn check() { let x = "compile("; /* compile(s) */ }\nfn f() { compile(s); }'))
    for family in FAMILIES.values():
        for path in (ROOT / family / "src").rglob("*.rs"):
            for line in recomputing_checks(path.read_text()):
                raise ValueError(f"{path.relative_to(ROOT)}:{line}: check must not call compile")
    print("PASS: pass check bodies do not call compile", flush=True)


def forbidden_import(source, feature_names):
    masked = mask_rust(source)
    names = "|".join(re.escape(name.replace("-", "_")) for name in feature_names)
    if names and re.search(rf"\b({names})\s*::|\b(?:use|extern\s+crate)\b[^;]*\b({names})\b", masked):
        return "core imports an external feature"
    return None


def check_feature_sources():
    for name, path in CORE.items():
        for source in (ROOT / path / "src").rglob("*.rs"):
            text = source.read_text()
            violation = forbidden_import(text, FEATURE_NAMES)
            if violation or FEATURE_PATH.search(text):
                raise ValueError(f"{source.relative_to(ROOT)}: core names an optional feature")
            if re.search(r"#\[doc\(hidden\)\][\s\S]{0,150}?\bpub\b", text):
                raise ValueError(f"{source.relative_to(ROOT)}: hidden public API in core")
    # pub(crate) is a Rust privacy boundary; forbid consumers naming it explicitly.
    private = []
    for name, path in CORE.items():
        for source in (ROOT / path / "src").rglob("*.rs"):
            module = source.relative_to(ROOT / path / "src").with_suffix("").parts
            qualified = name.replace("-", "_") + "::" + "::".join(x for x in module if x not in {"lib", "mod"})
            private += [(qualified.rstrip(":"), symbol) for symbol in re.findall(
                r"(?m)^pub\(crate\)\s+(?:fn|struct|enum|trait|type|const|mod)\s+(\w+)", mask_rust(source.read_text()))]
    for source in feature_files("*.rs", {"target", ".git"}):
        text = mask_rust(source.read_text())
        for crate, symbol in private:
            if re.search(rf"\b{re.escape(crate)}\s*::\s*{symbol}\b", text):
                raise ValueError(f"{source.relative_to(ROOT)} uses private core item {crate}::{symbol}")
    print("PASS: core has no feature references or hidden public APIs; no consumer uses private core items", flush=True)


def check_io_boundaries(packages):
    """Cargo metadata includes normal, dev, build and target-specific edges."""
    compiler_roots = {ROOT / folder for folder in (
        "foundation", "compiler", "languages", "passes", "planning/cq-planning",
        "backends/cpu", "distributions")}
    io_root = ROOT / "io"
    facade = ROOT / DISTRIBUTION
    for package in packages.values():
        owner = Path(package["manifest_path"]).resolve().parent
        compiler = any(owner.is_relative_to(root) for root in compiler_roots)
        loader = owner.is_relative_to(io_root)
        if not compiler and not loader:
            continue
        for dependency in package["dependencies"]:
            target = dependency["name"]
            paths = []
            if dependency.get("path"):
                paths.append(Path(dependency["path"]).resolve())
            if target in packages:
                paths.append(Path(packages[target]["manifest_path"]).resolve().parent)
            if compiler and owner != facade and any(path.is_relative_to(io_root) for path in paths):
                raise ValueError(f"compiler depends on IO: {package['name']} -> {target}")
            if loader and any(path.is_relative_to(root) for path in paths for root in compiler_roots):
                raise ValueError(f"IO depends on compiler: {package['name']} -> {target}")


# Cargo reports the actual package name separately from any local alias. Also
# reject new packages fetched from the engine repository, irrespective of name.
_ENGINE_NAME = re.compile(
    r"(?:(?:cq-(?:lang-|gpu-)?|gpu-)?datalog|srdatalog|(?:srd-)?doop|"
    r"ddisasm|codeql-blocks|polonius-(?:mini|plans|shared|gpu)|oracle-(?:mini|ascent|shared))(?:-|$)")
_ENGINE_REPO = re.compile(r"(?:^|[/:])srdatalog(?:\.git)?/?(?:[?#]|$)", re.I)
_ENGINE_ROOTS = tuple(map(Path, (
    "frontends/datalog", "backends/parallel", "backends/gpu/datalog",
    "backends/gpu/datalog-runtime", "planning/planners/cost",
    "planning/planners/portfolios/datalog", "applications/doop", "applications/doop-full",
    "applications/codeql-blocks", "applications/ddisasm", "applications/ddisasm-full",
    "applications/oracle", "applications/polonius",
)))


def _engine_package(name, source):
    return name == "cq-cost" or _ENGINE_NAME.match(name) or _ENGINE_REPO.search(source or "")


def _engine_path(path):
    if not path.is_relative_to(ROOT):
        return any(part.lower() == "srdatalog" for part in path.parts)
    relative = path.relative_to(ROOT)
    return any(relative.is_relative_to(root) for root in _ENGINE_ROOTS)


def check_layers(packages):
    """Keep every engine edge out; separately restrict production consumers."""
    components = {"foundation", "compiler", "languages", "passes", "runtime", "io",
                  "distributions", "planning", "frontends", "extensions", "backends", "testkit"}
    consumers = {"applications", "benchmarks", "examples", "experiments"}
    paths = {name: Path(p["manifest_path"]).parent for name, p in packages.items()}

    def layer(path):
        if path is None or not path.is_relative_to(ROOT) or path == ROOT:
            return None
        return path.relative_to(ROOT).parts[0]

    def targets(dep):
        path = paths.get(dep["name"])
        if path is not None:
            yield path
        if dep.get("path") and dep["path"] != str(path):
            yield Path(dep["path"]).resolve()

    engine_members = {name for name, path in paths.items()
                      if _engine_package(name, packages[name].get("source")) or _engine_path(path)}
    for name, package in packages.items():
        component = layer(paths[name]) in components
        for dep in package["dependencies"]:
            target = dep["name"]
            local = dep.get("path")
            if (target in engine_members or _engine_package(target, dep.get("source"))
                    or (local and local != str(paths.get(target)) and _engine_path(Path(local).resolve()))):
                raise ValueError(f"forbidden SRDatalog dependency: {name} -> {target}")
            if component and dep["kind"] != "dev" and any(layer(path) in consumers for path in targets(dep)):
                raise ValueError(f"production component depends on a consumer: {name} -> {target}")
    if engine_members:
        raise ValueError(f"SRDatalog workspace members: {sorted(engine_members)}")

    # The protocol is language-independent. The cost model can use CQ
    # languages, but must not depend on the frontends supplying its records.
    for owner in ("cq-stage", "cq-cost-model"):
        if owner not in packages:
            continue
        if owner == "cq-stage":
            roots, label = (ROOT / "languages", ROOT / "frontends"), "concrete language"
        else:
            roots, label = (ROOT / "frontends",), "frontend"
        pending = [owner]
        visited = {owner}
        while pending:
            name = pending.pop()
            package = packages[name]
            deps = package["dependencies"] if name == owner else production(package)
            for dep in deps:
                target = dep["name"]
                if any(path.is_relative_to(root) for path in targets(dep) for root in roots):
                    raise ValueError(f"{owner} depends on {label}: {name} -> {target}")
                if target in packages and target not in visited:
                    visited.add(target)
                    pending.append(target)


def check(data, announce=True):
    packages = {p["name"]: p for p in data["packages"]}
    check_io_boundaries(packages)
    check_layers(packages)
    for name, path in PATHS.items():
        package = packages[name]
        internal = {d["name"] for d in production(package) if "path" in d or d["name"] in packages}
        if name in LANGUAGES or name in FOUNDATION:
            base = {"cq-lang-vo": "cq-lang-cq", "cq-lang-ix": "cq-lang-ra", "cq-lang-structures": "cq-lang-physical", "cq-lang-sequence": "cq-lang-structures"}.get(name)
            allowed = {"cq-evidence"} if name in FOUNDATION else {"cq-syntax", "cq-stage", base} - {None}
            if package["features"]:
                raise ValueError(f"language features are forbidden: {name}")
        elif name in FAMILIES:
            edge = EDGES[name]
            required = {edge["source"], edge["target"]} - {"rust"}
            if not required <= set(LANGUAGES): raise ValueError(f"pass endpoints are not languages: {name}")
            adapters = {
                "cq-physical-realization": {"cq-print"},
                "cq-sequence-pull": {"cq-lang-structures", "cq-print", "cq-physical-realization"},
                # Catalog realization uses checked core selection/lowering,
                # never the optional feature frontends for those operations.
                "cq-sequence-plan": {"cq-structure-selection", "cq-sequence-lowering"},
                # Ordering reads counts and keys from the neutral evidence
                # document that the source's DeclaredEvidence carries.
                "cq-order": {"cq-evidence"},
            }.get(name, set())
            allowed = required | {"cq-syntax"} | adapters
            if internal & set(LANGUAGES) != required | (adapters & set(LANGUAGES)):
                raise ValueError(f"pass must depend on its endpoint and adapter languages: {name}: {internal}")
            if package["features"]:
                raise ValueError(f"pass features are forbidden: {name}")
        elif name in RUNTIME:
            allowed = set()
        elif name in IO:
            allowed = (set(IO) | set(RUNTIME)) - {name}
        elif name in TESTKIT:
            allowed = set(FOUNDATION) | set(LANGUAGES) | set(RUNTIME)
        elif name == "cq-stage":
            allowed = set(FOUNDATION)
        else:
            allowed = set(CORE) | (set(IO) if path == DISTRIBUTION else set())
        for dep in package["dependencies"]:
            target = dep["name"]
            local = Path(dep["path"]).resolve() if dep.get("path") else None
            if target in FEATURE_NAMES or (local and local.is_relative_to(ROOT) and consumer_group(local.relative_to(ROOT))):
                raise ValueError(f"core depends on an optional feature: {name} -> {target}")
            if dep["kind"] == "dev" and target in CORE and name in CORE:
                continue
            if dep["kind"] == "dev" and target == "core-pass-fixtures":
                continue
            if "path" not in dep and target not in packages: continue
            expected = Path(packages[target]["manifest_path"]).parent if target in packages else None
            permitted = allowed | (set(TESTKIT) if name in CORE and dep["kind"] == "dev" else set())
            if name in RUNTIME and dep["kind"] == "dev":
                permitted |= set(IO)
            if target not in permitted or local is None or local != expected:
                raise ValueError(f"forbidden {dep['kind'] or 'normal'} dependency: {name} -> {target}")
        for target in package["targets"]:
            if set(target["kind"]) & {"test", "example", "bench"}: continue
            if not Path(target["src_path"]).resolve().is_relative_to(ROOT / path):
                raise ValueError(f"source escapes its crate: {name}: {target['src_path']}")
        if name in ASSEMBLIES and package["features"]:
            raise ValueError(f"compiler, planning and distribution Cargo features are forbidden: {name}")
    if announce: print("PASS: packaged core, production components and consumer dependency boundaries", flush=True)
    return packages


def negative_dependency_checks(data):
    # A mutation changes one package only. All unmodified Cargo metadata can
    # be shared, including the much larger noncore workspace.
    def mutate(owner, dependency=None):
        packages = data["packages"].copy()
        index = next(i for i, package in enumerate(packages) if package["name"] == owner)
        package = packages[index] = packages[index].copy()
        if dependency is None:
            package["features"] = package["features"] | {"hidden": []}
        else:
            package["dependencies"] = [*package["dependencies"], dependency]
        return {"packages": packages}

    mutations = [("cq-physical-realization", "cq-storage", None, False),
                 ("cq-physical-realization", "cq-load", "build", False),
                 ("cq-physical-lowering", "cq-lang-ra", None, False),
                 ("cq-lang-ix", "cq-storage", None, False),
                 ("cq-lang-ix", "cq-lang-physical", None, False),
                 ("cq-physical-lowering", "cq-lang-vo", "build", False),
                 ("cq-physical-realization", "cq-storage", None, True)]
    for owner in ("cq-lang-ra", "cq-lang-physical"):
        mutations += [(owner, language, kind, remote)
                      for language in LANGUAGES if language != owner
                      for kind in (None, "build") for remote in (False, True)]
    mutations += [(owner, target, kind, remote)
                  for owner in COMPILER
                  if PATHS[owner] != DISTRIBUTION
                  for target in IO
                  for kind in (None, "dev", "build") for remote in (False, True)]
    mutations += [(owner, target, kind, remote)
                  for owner in IO for target in COMPILER
                  for kind in (None, "dev", "build") for remote in (False, True)]
    if FEATURE_NAMES:
        feature = sorted(FEATURE_NAMES)[0]
        mutations += [(owner, feature, kind, True)
                      for owner in CORE | TESTKIT for kind in (None, "dev", "build")]
    for testkit in TESTKIT:
        mutations += [(testkit, "cq-order", kind, remote)
                      for kind in (None, "dev", "build") for remote in (False, True)]
        mutations += [(testkit, "mini-linq", kind, False) for kind in (None, "dev", "build")]
        mutations += [(testkit, "cq-stage", "dev", False)]
        mutations += [(owner, testkit, kind, remote)
                      for owner in CORE for kind in (None, "build") for remote in (False, True)]
        mutations += [(owner, testkit, "dev", True) for owner in CORE]
    for owner, target, kind, remote in mutations:
        dep = {"name": target, "kind": kind, "optional": True, "rename": "innocent_alias", "target": "cfg(unix)"}
        if not remote: dep["path"] = str(ROOT / PATHS[target])
        try: check(mutate(owner, dep), announce=False)
        except ValueError: pass
        else: raise ValueError(f"guard accepted forbidden edge: {owner} -> {target}")
    for owner in ("cq-lang-ra", "cq-physical-lowering", "mini-linq", "mini-linq-macros"):
        try: check(mutate(owner), announce=False)
        except ValueError: pass
        else: raise ValueError(f"guard accepted language/pass feature: {owner}")
    print(f"PASS: {len(mutations)} forbidden dependency and 4 feature mutations rejected", flush=True)
    # The protocol itself cannot pull in concrete languages via test helpers.
    language_helpers = {p["name"] for p in data["packages"] if p["name"] in TESTKIT
                        and any(d["name"] in LANGUAGES for d in production(p))}
    for owner in CORE:
        for testkit in TESTKIT:
            dep = {"name": testkit, "kind": "dev", "optional": False,
                   "path": str(ROOT / TESTKIT[testkit])}
            altered = mutate(owner, dep)
            if owner == "cq-stage" and testkit in language_helpers:
                try: check(altered, announce=False)
                except ValueError: continue
                raise ValueError(f"protocol accepted a language through {testkit}")
            check(altered, announce=False)
    if TESTKIT: print("PASS: core testkit dev-dependencies are permitted", flush=True)


def closure(packages, name):
    selected, pending = set(), [name]
    while pending:
        current = pending.pop()
        if current in selected: continue
        selected.add(current)
        # Only the crate under test activates dev-dependencies.
        deps = packages[current]["dependencies"] if current == name else production(packages[current])
        pending.extend(d["name"] for d in deps if d["name"] in PATHS)
    return selected


def write_workspace(destination, selected):
    original = tomllib.loads((ROOT / "Cargo.toml").read_text())["workspace"]
    lines = ["[workspace]", 'resolver = "3"', 'exclude = ["tools/fixtures"]', "members = " + toml([str(PATHS[p]) for p in sorted(selected)]), "", "[workspace.package]"]
    lines += [f"{k} = {toml(v)}" for k, v in original["package"].items()]
    lines += ["", "[workspace.dependencies]"]
    selected_paths = {(ROOT / PATHS[name]).resolve() for name in selected}
    lines += [f"{k} = {toml(v)}" for k, v in original["dependencies"].items()
              if not isinstance(v, dict) or "path" not in v
              or (ROOT / v["path"]).resolve() in selected_paths]
    (destination / "Cargo.toml").write_text("\n".join(lines) + "\n")
    shutil.copy2(ROOT / "rust-toolchain.toml", destination / "rust-toolchain.toml")
    # Resolve third-party crates at the root's locked versions; a fresh offline
    # resolution fails once a locked version is yanked (zip 6.0.0 for duckdb).
    shutil.copy2(ROOT / "Cargo.lock", destination / "Cargo.lock")


def copy_component(destination, name, selected, tested):
    base = ROOT / PATHS[name]
    output = destination / PATHS[name]
    shutil.copytree(base / "src", output / "src")
    if (base / "tests").exists(): shutil.copytree(base / "tests", output / "tests")
    for filename in ("LICENSE-MIT", "LICENSE-APACHE"):
        if (base / filename).exists(): shutil.copy2(base / filename, output / filename)
    manifest = tomllib.loads((base / "Cargo.toml").read_text())
    # Preserve explicit targets under src/ and tests/, including binary names
    # that differ from Cargo's inferred name for src/bin/<file>.rs.
    targets = {kind: manifest.pop(kind, []) for kind in ("bin", "test")}
    manifest.pop("example", None)
    manifest["package"].pop("metadata", None)
    # Match closure(): dependency crates do not activate their own test deps.
    if name != tested: manifest.pop("dev-dependencies", None)
    for kind in ("dependencies", "dev-dependencies", "build-dependencies"):
        for dep in manifest.get(kind, {}):
            if dep in PATHS and dep not in selected:
                raise ValueError(f"isolated {name} test adds an undeclared language or pass: {dep}")
    lines = []
    for section, values in manifest.items():
        lines.append(f"[{section}]")
        lines.extend(f"{k} = {toml(v)}" for k, v in values.items())
        lines.append("")
    for kind, entries in targets.items():
        for entry in entries:
            lines += [f"[[{kind}]]"] + [f"{k} = {toml(v)}" for k, v in entry.items()]
    (output / "Cargo.toml").write_text("\n".join(lines) + "\n")


def isolate(packages, only=()):
    logdir = ROOT / "target/component-logs"; logdir.mkdir(parents=True, exist_ok=True)
    for name in PATHS:
        if only and name not in only: continue
        selected = closure(packages, name)
        if name not in IO:
            selected |= closure(packages, "cq-syntax")
        with tempfile.TemporaryDirectory(prefix=f"mini-linq-{name}-") as temporary:
            destination = Path(temporary)
            write_workspace(destination, selected)
            for package in selected: copy_component(destination, package, selected, name)
            if name == "cq-evidence":
                (destination / "doc").mkdir()
                shutil.copy2(ROOT / "doc/planner-evidence.schema.json", destination / "doc")
            if name not in TESTKIT:
                if "mini-linq" in selected:
                    shutil.copytree(ROOT / "tools/fixtures/pass-macros", destination / "tools/fixtures/pass-macros", ignore=shutil.ignore_patterns("target", "Cargo.lock"))
                # Runtime source is a generated-code execution fixture, never a compiler dependency.
                shutil.copytree(ROOT / "runtime/cq-storage/src", destination / "runtime/cq-storage/src", dirs_exist_ok=True)
            env = os.environ.copy(); env["CARGO_TARGET_DIR"] = str(ROOT / "target/component-isolation"); env["CARGO_TERM_COLOR"] = "never"
            command = ["cargo", "test", "-p", name, "--no-default-features", "--offline"]
            with (logdir / f"{name}.log").open("w") as log:
                result = subprocess.run(command, cwd=destination, env=env, stdout=log, stderr=subprocess.STDOUT)
            if result.returncode: raise ValueError(f"isolation failed: {name}; see {logdir / (name + '.log')}")
            if name in FAMILIES | LANGUAGES | FOUNDATION | TESTKIT:
                if not re.search(r"test result: ok\. [1-9][0-9]* passed", (logdir / f"{name}.log").read_text()):
                    raise ValueError(f"isolation executed no tests: {name}")
            detail = "with only: " + ", ".join(sorted(selected - {name}))
            print(f"PASS: {name} {detail}", flush=True)


def frontends():
    subprocess.run(["cargo", "test", "-p", "mini-linq", "--test", "pipeline", "--locked"], cwd=ROOT, check=True)
    print("PASS: public default/custom pipeline and surface boundaries", flush=True)


def consumers():
    for target in ("physical_query", "denotation", "openings", "provenance", "dispatch", "pass_contracts"):
        subprocess.run(["cargo", "test", "-p", "mini-linq", "--test", target, "--locked"], cwd=ROOT, check=True, stdout=subprocess.DEVNULL)
        print(f"PASS: consumer {target}", flush=True)


def check_workspace_layers(packages):
    """Follow workspace-crossing adapters without building device crates."""
    combined = packages.copy()
    for workspace in (ROOT, ROOT / "backends/gpu", ROOT / "backends/metal", ROOT / "runtime/verify/kani"):
        # --no-deps exposes optional and target-specific declarations, while
        # the lock also sees indirect dependencies of third-party packages.
        lock = workspace / "Cargo.lock"
        for package in tomllib.loads(lock.read_text())["package"]:
            if _engine_package(package["name"], package.get("source")):
                raise ValueError(f"{lock.relative_to(ROOT)} resolves SRDatalog package {package['name']}")
        if workspace == ROOT:
            continue
        manifest = workspace / "Cargo.toml"
        data = json.loads(subprocess.check_output(
            ["cargo", "metadata", "--manifest-path", str(manifest),
             "--offline", "--no-deps", "--format-version=1"], cwd=ROOT))
        for package in data["packages"]:
            name = package["name"]
            if name in combined and combined[name]["manifest_path"] != package["manifest_path"]:
                raise ValueError(f"ambiguous workspace package: {name}")
            combined[name] = package
    check_layers(combined)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--planner-inventory", action="store_true",
                        help="print the portable planner registration and policy inventory as JSON and exit")
    parser.add_argument("--isolate", action="store_true")
    parser.add_argument("--frontends", action="store_true")
    parser.add_argument("--consumers", action="store_true")
    parser.add_argument("--only", action="append", default=[])
    args = parser.parse_args()
    data = metadata()
    if args.planner_inventory:
        print(json.dumps(planner_inventory(data), sort_keys=True, indent=2))
        return
    check_feature_ownership(data)
    packages = check(data)
    check_workspace_layers(packages)
    negative_dependency_checks(data); check_independent_relations(); check_feature_sources()
    if args.isolate: isolate(packages, args.only)
    if args.frontends: frontends()
    if args.consumers: consumers()


if __name__ == "__main__":
    main()
