# Source and dependency provenance

MiniLinq preserves the public history of [StarGazerM/mini_linq](https://github.com/StarGazerM/mini_linq), including [the planner-boundary change](https://github.com/StarGazerM/mini_linq/commit/689b6e79d9). To reproduce work from the combined tree, see [the pre-split revision](https://github.com/lian-project/mini-linq/tree/1ad380f70e).

[SRDatalog](https://github.com/lian-project/srdatalog) (`cq-datalog` v0.5.0-alpha.1) now pins MiniLinq by exact Git revision. MiniLinq has no dependency on SRDatalog and needs no sibling checkout. For recursive builds, use the revision in SRDatalog's manifest rather than assuming the two default branches match.

## Git dependencies

Cargo uses the revisions below, not the tips of the forks. The upstream links identify the exact source from which each Lian branch starts.

| Repository | Purpose | Source and license |
| --- | --- | --- |
| [syn_derive](https://github.com/Lian-Project/syn_derive/tree/97bbe5871ac5ca8e9ba64cf50ba78d75e8cb2562) | Compiler syntax derivations | [Maintainer revision](https://github.com/StarGazerM/syn_derive/commit/97bbe5871ac5ca8e9ba64cf50ba78d75e8cb2562) of [Kyuuhachi/syn_derive](https://github.com/Kyuuhachi/syn_derive); MIT or Apache-2.0 per its manifest |
| [cuda-oxide](https://github.com/Lian-Project/cuda-oxide/tree/57eacecc081fe1809a815ae4ca32643884dce15b) | Rust GPU compiler and device crates | [Maintainer revision](https://github.com/StarGazerM/cuda-oxide/commit/57eacecc081fe1809a815ae4ca32643884dce15b) of [NVIDIA/cuda-rust](https://github.com/NVIDIA/cuda-rust); Apache-2.0 |
| [rccl](https://github.com/Lian-Project/rccl/tree/514cc924c571c5aa23e8568060d5111b6e914aea) | Rust CUDA primitives | [StarGazerM/rccl](https://github.com/StarGazerM/rccl/commit/317e8bf11936af91533e5da16370b9eac7bb81a2) with Cargo source URLs relocated; MIT or Apache-2.0, subject to its third-party notices |

The [portable manifest](../Cargo.toml) pins `syn_derive`. The [GPU manifest](../backends/gpu/Cargo.toml) also pins CUDA and RCCL. Its `[patch]` sections deliberately replace selected crates with [local sources](../backends/gpu/vendor); a Git revision alone does not identify those implementations.

## Updating a fork

Publish the dependency commit before changing a consumer. Match the CUDA source URL and revision across RCCL, the GPU workspace, vendor manifests and the [generated conformance crate](../conformance/gpu/fuzz/src/main.rs). Cargo treats the same crate from different Git sources as separate crates, even if their contents match.

Refresh the affected lockfiles without unrelated upgrades. Check the [portable](../Cargo.lock), [GPU](../backends/gpu/Cargo.lock) and [Metal](../backends/metal/Cargo.lock) workspaces. Run the [affected regression checks](../CONTRIBUTING.md) and the relevant [device tests](../backends/gpu/README.md) on supported hardware. Update downstream pins and lockfiles in their own repositories after publishing the new revision. Never rewrite historical benchmark evidence to point to a new source.
