mod authored {
    cq_workload_macros::workload_query! {
        struct CatalogQuery;
        relation R(x: i32);
        relation S(x: i32);
        answer(x) :- R(x), S(x);
    }
}

#[test]
fn absolute_callback_path_captures_the_whole_catalog_query() {
    let captured = authored::with_query!(::core::stringify);
    let parsed: cq_lang_cq::Program = syn::parse_str(captured).unwrap();
    assert_eq!(parsed.name, "CatalogQuery");
    assert_eq!(parsed.inputs().count(), 2);
    assert_eq!(parsed, authored::module().unwrap());
    assert!(authored::RUST_PATH.ends_with("catalog.rs"));
}
