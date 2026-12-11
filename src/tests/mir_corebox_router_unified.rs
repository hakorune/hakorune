use crate::ast::ASTNode;
use crate::mir::{ArrayElementWriteKind, Callee, MirCompiler, MirInstruction, MirModule, MirType};
use crate::parser::NyashParser;

fn unified_stage3_config() -> hakorune_runtime::test_support::ScopedTestConfig {
    hakorune_runtime::test_support::ScopedTestConfig::apply(&[
        ("NYASH_FEATURES", Some("stage3")),
        ("NYASH_MIR_UNIFIED_CALL", Some("1")),
    ])
}

fn compile_src(src: &str) -> MirModule {
    let _ = hakorune_runtime::runtime::ring0::ensure_global_ring0_initialized();
    let ast: ASTNode = NyashParser::parse_from_string(src).expect("parse ok");
    let mut compiler = MirCompiler::with_options(false);
    compiler.compile(ast).expect("compile ok").module
}

fn method_call_arg_lens(module: &MirModule, box_name: &str, method: &str) -> Vec<usize> {
    let mut arg_lens = Vec::new();
    for function in module.functions.values() {
        for block in function.blocks.values() {
            for inst in &block.instructions {
                if let MirInstruction::ArrayElementWrite { kind, index, .. } = inst {
                    let matches = match (method, kind) {
                        ("push", ArrayElementWriteKind::Push)
                        | ("set", ArrayElementWriteKind::Set)
                        | ("insert", ArrayElementWriteKind::Insert) => true,
                        _ => false,
                    };
                    if matches {
                        arg_lens.push(2 + if index.is_some() { 1 } else { 0 });
                    }
                    continue;
                }
                let (callee, args) = match inst {
                    MirInstruction::Call(call) => (Some(&call.callee), &call.args),

                    _ => continue,
                };
                let matches = match callee {
                    Some(Callee::Method {
                        box_name: call_box,
                        method: call_method,
                        ..
                    }) => call_box == box_name && call_method == method,
                    Some(Callee::SameModuleInstance { key, .. }) => {
                        key.owner() == box_name && key.name() == method
                    }
                    _ => false,
                };
                if matches {
                    arg_lens.push(args.len());
                }
            }
        }
    }
    arg_lens
}

fn method_call_result_types(
    module: &MirModule,
    box_name: &str,
    method: &str,
) -> Vec<Option<MirType>> {
    let mut result_types = Vec::new();
    for function in module.functions.values() {
        for block in function.blocks.values() {
            for inst in &block.instructions {
                if box_name == "ArrayBox" && method == "get" {
                    if let MirInstruction::ArrayRead {
                        dst,
                        operation: crate::mir::instruction::ArrayReadOperationV1::Element { .. },
                        ..
                    } = inst
                    {
                        result_types.push(
                            dst.and_then(|dst| function.metadata.value_types.get(&dst).cloned()),
                        );
                        continue;
                    }
                }
                if let MirInstruction::ArrayElementWrite { kind, .. } = inst {
                    if method == "insert" && *kind == ArrayElementWriteKind::Insert {
                        result_types.push(Some(MirType::Void));
                    }
                    continue;
                }
                let (dst, callee) = match inst {
                    MirInstruction::Call(call) => (call.dst, Some(&call.callee)),

                    _ => continue,
                };
                let matches = match callee {
                    Some(Callee::Method {
                        box_name: call_box,
                        method: call_method,
                        ..
                    }) => call_box == box_name && call_method == method,
                    Some(Callee::SameModuleInstance { key, .. }) => {
                        key.owner() == box_name && key.name() == method
                    }
                    _ => false,
                };
                if matches {
                    result_types
                        .push(dst.and_then(|dst| function.metadata.value_types.get(&dst).cloned()));
                }
            }
        }
    }
    result_types
}

#[path = "mir_corebox_router_unified/array.rs"]
mod array;
#[path = "mir_corebox_router_unified/map.rs"]
mod map;
#[path = "mir_corebox_router_unified/string.rs"]
mod string;
