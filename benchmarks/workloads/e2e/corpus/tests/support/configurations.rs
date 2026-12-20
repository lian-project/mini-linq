// Named choices; each identifier spells out the values in axis order.
// The integer witness is emitted beside the corresponding executable test.
// Registrations follow Pipeline::rejection on the current checked physical plan:
// native leading merges need ordered hosts; push cannot consume retained merges.
// configuration_consistency checks eligibility separately from pairwise coverage.
// M6a exposes Hypergraph intersection merges after absorbing its semijoin.
// Its push witnesses therefore use probes; the ordered BTreeMap pull witness
// still exercises the retained merge, and classic.rs checks family pair coverage.
macro_rules! configuration {
    (source_order_atom_at_a_time_probe_keep_first_slice_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 0, 0, 0, 0, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take] slice [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_atom_at_a_time_probe_keep_first_slice_default_eager_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 0, 0, 0, 0, 0, 0, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take] slice [positional];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (source_order_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 0, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 0, 0, 1, 0, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_atom_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 0, 1, 1, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 0, 1, 1, 2, 1, 0, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (source_order_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 1, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_atom_at_a_time_merge_canon_first_hashmap_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 1, 1, 0, 1, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take_hash] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_atom_at_a_time_merge_canon_smallest_btreemap_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [0, 1, 1, 1, 2, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_variable_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 0, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 0, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_variable_at_a_time_probe_keep_smallest_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 0, 0, 1, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 0, 1, 0, 0, 1, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 1, 0, 1, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 1, 0, 1, 2, 0, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (source_order_variable_at_a_time_merge_canon_first_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 1, 1, 0, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [1, 1, 1, 1, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [source_order, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 0, 0, 0, 1, 1, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (hypergraph_probe_keep_smallest_hashmap_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 0, 0, 1, 1, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_hash] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (hypergraph_probe_keep_smallest_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 0, 0, 1, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (hypergraph_probe_canon_first_slice_default_eager_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 0, 1, 0, 0, 0, 0, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [positional];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 0, 1, 1, 0, 1, 0, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (hypergraph_merge_keep_first_hashmap_default_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 1, 0, 0, 1, 0, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (hypergraph_merge_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 1, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 1, 0, 0, 2, 1, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (hypergraph_merge_canon_first_slice_default_eager_pull_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 1, 1, 0, 0, 0, 0, 0, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [positional];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (hypergraph_merge_canon_smallest_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [2, 1, 1, 1, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [hypergraph];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_connected_atom_at_a_time_probe_keep_first_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [3, 0, 0, 0, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_connected_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [3, 0, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [3, 0, 1, 0, 0, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_atom_at_a_time_merge_canon_smallest_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [3, 1, 1, 1, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_variable_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 0, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 0, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_variable_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 0, 0, 0, 2, 0, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_connected_variable_at_a_time_probe_keep_smallest_slice_default_eager_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 0, 0, 1, 0, 0, 0, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 0, 1, 0, 0, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 0, 1, 1, 2, 0, 0, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 1, 0, 1, 1, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_hash] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_variable_at_a_time_merge_canon_first_hashmap_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 1, 1, 0, 1, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take_hash] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_eager_pull_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 1, 1, 1, 0, 1, 0, 0, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [4, 1, 1, 1, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix connected, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 0, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_eager_pull_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 0, 0, 1, 0, 1, 0, 0, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_default_eager_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 0, 0, 1, 0, 0, 0, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 0, 0, 1, 0, 1, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_atom_at_a_time_probe_canon_first_hashmap_default_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 0, 1, 0, 1, 0, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_atom_at_a_time_probe_canon_first_btreemap_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 0, 1, 0, 2, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take_btree] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 0, 1, 1, 2, 0, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [5, 1, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 0, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_variable_at_a_time_probe_canon_first_hashmap_default_eager_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 0, 1, 0, 1, 0, 0, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 0, 1, 1, 0, 1, 0, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 0, 1, 1, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 1, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 1, 0, 0, 1, 0, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (prefix_min_arity_variable_at_a_time_merge_keep_smallest_slice_sorted_lazy_pull_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 1, 0, 1, 0, 1, 1, 0, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 1, 0, 1, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [6, 1, 1, 1, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [prefix min_arity, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 0, 0, 0, 0, 0, 0, 0, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take] slice [positional];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 0, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 0, 0, 0, 1, 0, 0, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 0, 0, 0, 2, 0, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_atom_at_a_time_probe_keep_smallest_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 0, 0, 1, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_atom_at_a_time_probe_canon_first_slice_default_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 0, 1, 0, 0, 0, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [positional];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_atom_at_a_time_probe_canon_smallest_slice_sorted_eager_pull_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 0, 1, 1, 0, 1, 0, 0, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 1, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_atom_at_a_time_merge_keep_first_btreemap_sorted_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 1, 0, 0, 2, 1, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_atom_at_a_time_merge_keep_smallest_btreemap_sorted_lazy_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 1, 0, 1, 2, 1, 1, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_atom_at_a_time_merge_canon_smallest_slice_sorted_eager_pull_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 1, 1, 1, 0, 1, 0, 0, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_atom_at_a_time_merge_canon_smallest_slice_sorted_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [7, 1, 1, 1, 0, 1, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, atom_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 0, 0, 0, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 0, 0, 1, 2, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 0, 0, 1, 2, 0, 0, 1, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_btree] map [];
        payload: [];
        membership: [];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 0, 1, 0, 0, 1, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 0, 1, 0, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_variable_at_a_time_probe_canon_smallest_hashmap_sorted_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 0, 1, 1, 1, 1, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_hash] map [];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_variable_at_a_time_merge_keep_first_slice_default_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 1, 0, 0, 0, 0, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take] slice [positional];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
    (elimination_variable_at_a_time_merge_keep_first_hashmap_default_eager_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 1, 0, 0, 1, 0, 0, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [];
        host: [take_hash] map [];
        payload: [];
        membership: [];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 1, 0, 1, 1, 0, 1, 0, 0];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take_hash] map [];
        payload: [];
        membership: [cq_rewrites::lazy_semijoins,];
        printer: mini_linq::passes::translate_pull; }
    };
    (elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional, $case:ident) => {
        pub const CONFIG: [usize; 9] = [8, 1, 1, 1, 0, 1, 1, 1, 1];
        pipeline_configuration! { $case, golden_scenarios; planner: [elimination, variable_at_a_time];
        merge: [cq_rewrites::merge_joins,];
        canon: [cq_rewrites::eager_distinct,];
        intersection: [cq_rewrites::min_driven_intersections,];
        host: [take] slice [positional];
        payload: [cq_workload_passes::sorted_payload,];
        membership: [cq_rewrites::lazy_semijoins,];
        print_input: structures;
        printer: own_push::push; }
    };
}

macro_rules! configurations {
    ($case:ident; $($configuration:ident),+ $(,)?) => {
        extend_configurations!($case; $($configuration),+);
    };
}

macro_rules! case_configurations {
    (intersection, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        hypergraph_probe_canon_first_slice_default_eager_push_positional,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
    ); };
    (oriented_chain, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_first_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised,
        prefix_connected_atom_at_a_time_merge_canon_smallest_btreemap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_smallest_slice_default_eager_push_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_first_btreemap_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_smallest_hashmap_sorted_eager_pull_unadvised,
        hypergraph_merge_canon_first_slice_default_eager_pull_positional,
        source_order_variable_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_keep_first_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_first_hashmap_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_atom_at_a_time_merge_canon_smallest_slice_sorted_eager_pull_positional,
        elimination_variable_at_a_time_merge_keep_first_slice_default_lazy_push_positional,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_default_eager_push_positional,
        source_order_atom_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional,
        source_order_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        hypergraph_probe_keep_smallest_btreemap_default_eager_pull_unadvised,
        source_order_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
    ); };
    (claw, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_first_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised,
        prefix_connected_atom_at_a_time_merge_canon_smallest_btreemap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_smallest_slice_default_eager_push_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_first_btreemap_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_smallest_hashmap_sorted_eager_pull_unadvised,
        hypergraph_merge_keep_first_btreemap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_keep_first_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_first_hashmap_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_variable_at_a_time_merge_keep_first_slice_default_lazy_push_positional,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_default_eager_push_positional,
        elimination_atom_at_a_time_probe_canon_smallest_slice_sorted_eager_pull_positional,
        source_order_atom_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional,
        source_order_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        hypergraph_probe_keep_smallest_btreemap_default_eager_pull_unadvised,
        source_order_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        elimination_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
    ); };
    (fact_star, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (triangle, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_first_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_first_slice_sorted_lazy_push_positional,
        hypergraph_probe_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        prefix_connected_atom_at_a_time_merge_canon_smallest_btreemap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_eager_pull_positional,
        prefix_min_arity_variable_at_a_time_probe_canon_first_hashmap_default_eager_push_unadvised,
        elimination_atom_at_a_time_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_first_hashmap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_smallest_hashmap_default_eager_pull_unadvised,
        hypergraph_probe_canon_first_slice_default_eager_push_positional,
        prefix_connected_atom_at_a_time_probe_keep_first_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_eager_pull_positional,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_slice_sorted_lazy_pull_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_first_hashmap_default_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_canon_first_slice_default_lazy_push_positional,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_positional,
        source_order_atom_at_a_time_merge_canon_smallest_btreemap_sorted_lazy_pull_unadvised,
        source_order_atom_at_a_time_probe_keep_first_slice_default_eager_push_positional,
        hypergraph_merge_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_smallest_hashmap_default_eager_pull_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_pull_unadvised,
        source_order_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
    ); };
    (cycle_4, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
    ); };
    (spade, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
    ); };
    (barbell, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_atom_at_a_time_merge_canon_smallest_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
    ); };
    (loomis_whitney_4, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_atom_at_a_time_merge_canon_smallest_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
    ); };
    (retail_h03, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_first_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised,
        prefix_connected_atom_at_a_time_merge_canon_smallest_btreemap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_smallest_slice_default_eager_push_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_first_btreemap_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_smallest_hashmap_sorted_eager_pull_unadvised,
        hypergraph_merge_keep_first_btreemap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_keep_first_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_first_hashmap_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_variable_at_a_time_merge_keep_first_slice_default_lazy_push_positional,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_default_eager_push_positional,
        elimination_atom_at_a_time_probe_canon_smallest_slice_sorted_eager_pull_positional,
        source_order_atom_at_a_time_probe_canon_smallest_slice_sorted_lazy_push_positional,
        source_order_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        hypergraph_probe_keep_smallest_btreemap_default_eager_pull_unadvised,
        source_order_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_merge_keep_first_btreemap_default_eager_pull_unadvised,
        elimination_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
    ); };
    (retail_h05, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_h07, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_h08, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_h09, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        hypergraph_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_h21_positive, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_d19, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_d27, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_d72_inner, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_probe_keep_first_btreemap_default_eager_pull_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_btreemap_default_lazy_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (retail_d85, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_probe_keep_first_hashmap_sorted_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        source_order_atom_at_a_time_probe_keep_first_hashmap_default_eager_pull_unadvised,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        hypergraph_merge_keep_first_btreemap_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
    (cartesian_product, $case:ident) => { configurations!($case;
        source_order_atom_at_a_time_probe_keep_smallest_slice_default_eager_pull_unadvised,
        source_order_atom_at_a_time_merge_canon_first_hashmap_sorted_lazy_pull_unadvised,
        source_order_atom_at_a_time_probe_canon_smallest_btreemap_sorted_eager_push_unadvised,
        source_order_variable_at_a_time_probe_canon_first_slice_sorted_lazy_push_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_hashmap_default_eager_pull_unadvised,
        source_order_variable_at_a_time_merge_keep_smallest_btreemap_default_lazy_pull_unadvised,
        source_order_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        hypergraph_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        hypergraph_merge_keep_first_hashmap_default_lazy_push_unadvised,
        hypergraph_merge_keep_first_btreemap_sorted_eager_pull_unadvised,
        hypergraph_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_connected_atom_at_a_time_probe_canon_first_slice_sorted_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_first_slice_default_eager_pull_unadvised,
        prefix_connected_variable_at_a_time_merge_keep_smallest_hashmap_sorted_lazy_pull_unadvised,
        prefix_connected_variable_at_a_time_probe_canon_smallest_btreemap_default_eager_push_unadvised,
        prefix_connected_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        prefix_min_arity_atom_at_a_time_probe_keep_smallest_slice_sorted_lazy_push_unadvised,
        prefix_min_arity_atom_at_a_time_probe_canon_smallest_btreemap_default_lazy_pull_unadvised,
        prefix_min_arity_variable_at_a_time_probe_canon_smallest_slice_sorted_eager_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_first_hashmap_default_lazy_push_unadvised,
        prefix_min_arity_variable_at_a_time_merge_keep_smallest_btreemap_default_eager_pull_unadvised,
        prefix_min_arity_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
        elimination_atom_at_a_time_merge_canon_smallest_slice_sorted_lazy_pull_unadvised,
        elimination_atom_at_a_time_probe_keep_first_hashmap_default_eager_push_unadvised,
        elimination_atom_at_a_time_merge_keep_smallest_btreemap_sorted_lazy_push_unadvised,
        elimination_atom_at_a_time_probe_keep_first_slice_default_eager_pull_positional,
        elimination_variable_at_a_time_probe_canon_first_slice_sorted_eager_pull_unadvised,
        elimination_variable_at_a_time_merge_keep_smallest_hashmap_default_lazy_pull_unadvised,
        elimination_variable_at_a_time_probe_keep_smallest_btreemap_default_eager_push_unadvised,
        elimination_variable_at_a_time_merge_canon_smallest_slice_sorted_lazy_push_positional,
    ); };
}
