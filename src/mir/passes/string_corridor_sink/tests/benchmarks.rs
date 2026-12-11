use super::*;

#[test]
fn benchmark_substring_only_compiles_without_substring_len_calls() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/benchmarks/bench_kilo_micro_substring_only.hako"
    );
    let source = std::fs::read_to_string(path).expect("benchmark source");
    let prepared =
        crate::runner::modes::common_util::source_hint::prepare_source_minimal(&source, path)
            .expect("prepare benchmark source");
    let ast = NyashParser::parse_from_string(&prepared).expect("parse benchmark");
    let mut compiler = MirCompiler::with_options(true);
    let result = compiler
        .compile_with_source(ast, Some(path))
        .expect("compile benchmark");
    let substring_len_calls: Vec<String> = result
        .module
        .functions
        .iter()
        .flat_map(|(name, function)| {
            function.blocks.iter().flat_map(move |(bbid, block)| {
                block
                    .instructions
                    .iter()
                    .filter_map(move |inst| match inst {
                        MirInstruction::Call(crate::mir::definitions::MirCall {
                            callee: Callee::Extern(callee),
                            ..
                        }) if callee == SUBSTRING_LEN_EXTERN => {
                            Some(format!("fn={name} bb={} inst={inst:?}", bbid.0))
                        }
                        _ => None,
                    })
            })
        })
        .collect();
    assert!(
        substring_len_calls.is_empty(),
        "benchmark should fuse substring_len_hii away, found {:?}",
        substring_len_calls
    );
}

#[test]
fn benchmark_len_substring_views_compiles_without_loop_string_consumers() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/benchmarks/bench_kilo_micro_len_substring_views.hako"
    );
    let source = std::fs::read_to_string(path).expect("benchmark source");
    let prepared =
        crate::runner::modes::common_util::source_hint::prepare_source_minimal(&source, path)
            .expect("prepare benchmark source");
    let ast = NyashParser::parse_from_string(&prepared).expect("parse benchmark");
    let mut compiler = MirCompiler::with_options(true);
    let result = compiler
        .compile_with_source(ast, Some(path))
        .expect("compile benchmark");
    let mut leftover_string_consumers = Vec::new();
    for (name, function) in &result.module.functions {
        for (bbid, block) in &function.blocks {
            for inst in &block.instructions {
                match inst {
                    MirInstruction::Call(crate::mir::definitions::MirCall {
                        callee: Callee::Extern(callee),
                        ..
                    }) if callee == SUBSTRING_LEN_EXTERN => leftover_string_consumers.push(
                        format!("fn={name} bb={} extern={callee} inst={inst:?}", bbid.0),
                    ),
                    MirInstruction::Call(crate::mir::definitions::MirCall {
                        callee:
                            Callee::Method {
                                box_name,
                                method,
                                receiver: Some(_),
                                ..
                            },
                        ..
                    }) if method == "length" && box_name == "RuntimeDataBox" => {
                        leftover_string_consumers.push(format!(
                            "fn={name} bb={} runtime-data length inst={inst:?}",
                            bbid.0
                        ))
                    }
                    _ => {}
                }
            }
        }
    }

    assert!(
        leftover_string_consumers.is_empty(),
        "len_substring_views should fuse away loop string consumers, found {:?}",
        leftover_string_consumers
    );
}

#[test]
fn benchmark_meso_substring_concat_len_compiles_to_arithmetic_len() {
    hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/benchmarks/bench_kilo_meso_substring_concat_len.hako"
    );
    let source = std::fs::read_to_string(path).expect("benchmark source");
    let prepared =
        crate::runner::modes::common_util::source_hint::prepare_source_minimal(&source, path)
            .expect("prepare benchmark source");
    let ast = NyashParser::parse_from_string(&prepared).expect("parse benchmark");
    let mut compiler = MirCompiler::with_options(true);
    let result = compiler
        .compile_with_source(ast, Some(path))
        .expect("compile benchmark");

    let mut leftover_string_consumers = Vec::new();
    for (name, function) in &result.module.functions {
        for (bbid, block) in &function.blocks {
            for inst in &block.instructions {
                match inst {
                    MirInstruction::Call(crate::mir::definitions::MirCall {
                        callee: Callee::Extern(callee),
                        ..
                    }) if callee == SUBSTRING_LEN_EXTERN
                        || callee == "nyash.string.substring_hii" =>
                    {
                        leftover_string_consumers.push(format!(
                            "fn={name} bb={} extern={callee} inst={inst:?}",
                            bbid.0
                        ));
                    }
                    MirInstruction::Call(crate::mir::definitions::MirCall {
                        callee:
                            Callee::Method {
                                method,
                                receiver: Some(_),
                                ..
                            },
                        ..
                    }) if matches!(method.as_str(), "substring" | "slice") => {
                        leftover_string_consumers.push(format!(
                            "fn={name} bb={} method={method} inst={inst:?}",
                            bbid.0
                        ));
                    }
                    _ => {}
                }
            }
        }
    }

    assert!(
        leftover_string_consumers.is_empty(),
        "meso substring concat len should fold to arithmetic, found {:?}",
        leftover_string_consumers
    );
}
