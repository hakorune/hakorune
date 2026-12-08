#!/usr/bin/env python3
"""
Nyash LLVM Python Backend - Main Builder
Following the design principles in docs/development/design/legacy/LLVM_LAYER_OVERVIEW.md
"""

import json
import sys
import os
import re
from typing import Dict, Any, Optional, List, Tuple
import llvmlite.ir as ir
import llvmlite.binding as llvm

from builders.legacy_block_lower import (
    setup_phi_placeholders as _legacy_setup_phi_placeholders,
    lower_block as _legacy_lower_block,
    finalize_phis as _legacy_finalize_phis,
)
from trace import debug as trace_debug
from build_opts import create_target_machine_for_target, resolve_build_options
from mir_analysis import scan_call_arities
from builders.numeric_loop_policy import (
    apply_numeric_loop_pass_policy as _apply_numeric_loop_pass_policy,
)
from builders.ipo_build_policy import (
    resolve_ipo_build_policy as _resolve_ipo_build_policy,
    summarize_ipo_contracts as _summarize_ipo_contracts,
    thinlto_companion_path as _thinlto_companion_path,
)
from builders.pgo_build_policy import (
    resolve_pgo_build_policy as _resolve_pgo_build_policy,
    pgo_sidecar_path as _pgo_sidecar_path,
)

from resolver import Resolver
from mir_reader import build_builder_input
from instructions.typed_object_exact import exact_object_plans
from instructions.llvm_attrs import apply_runtime_llvm_attrs as _apply_runtime_llvm_attrs

_FUNC_DECL_RE = re.compile(r"^define\b.*@([^(]+)\(")
_BLOCK_LABEL_RE = re.compile(r"^([A-Za-z$._][\w$.-]*):")
_BR_LABEL_RE = re.compile(r"label\s+%([A-Za-z$._][\w$.-]*)")
_PHI_DEF_RE = re.compile(r"^([%A-Za-z$._][\w$.\-]*)\s*=\s*phi\b")
_PHI_INCOMING_PRED_RE = re.compile(r",\s*%([A-Za-z$._][\w$.-]*)\s*\]")


def _safe_trace_debug(message: str) -> None:
    try:
        trace_debug(message)
    except (AttributeError, KeyError, RuntimeError, TypeError, ValueError):
        pass


def _sanitize_empty_phi_rows(ir_text: str) -> str:
    """Drop malformed PHI rows that were emitted without incoming pairs.

    Keep-lane llvmlite compatibility may still predeclare helper PHIs such as
    string-pointer carriers. When those helpers fail to wire any incoming edges,
    llvmlite renders lines like `%"phi_strptr_11" = phi  i8*`, which LLVM
    rejects before we can reach verifier-level diagnostics.
    """
    fixed_lines = []
    for line in ir_text.splitlines():
        if " = phi " in line and "[" not in line:
            continue
        fixed_lines.append(line)
    return "\n".join(fixed_lines)


def _first_phi_verify_mismatch(ir_text: str) -> Optional[Dict[str, Any]]:
    """Best-effort detector for PHI predecessor/incoming mismatch from textual IR."""
    current_func: Optional[str] = None
    current_block: Optional[str] = None
    block_preds: Dict[str, set[str]] = {}
    phi_rows: List[Dict[str, Any]] = []

    def flush_current_function() -> Optional[Dict[str, Any]]:
        if current_func is None:
            return None
        for row in phi_rows:
            cfg_preds = sorted(block_preds.get(row["block"], set()))
            incoming_preds = list(row["incoming_preds"])
            if len(incoming_preds) != len(cfg_preds) or set(incoming_preds) != set(cfg_preds):
                return {
                    "function": current_func,
                    "block": row["block"],
                    "phi": row["phi"],
                    "incoming_count": len(incoming_preds),
                    "pred_count": len(cfg_preds),
                    "incoming_preds": incoming_preds,
                    "cfg_preds": cfg_preds,
                    "line": row["line"],
                }
        return None

    for raw_line in ir_text.splitlines():
        line = raw_line.strip()
        if not line:
            continue

        if current_func is None:
            m_func = _FUNC_DECL_RE.match(line)
            if m_func:
                current_func = m_func.group(1)
                current_block = None
                block_preds = {}
                phi_rows = []
            continue

        if line.startswith("}"):
            mismatch = flush_current_function()
            if mismatch is not None:
                return mismatch
            current_func = None
            current_block = None
            continue

        m_label = _BLOCK_LABEL_RE.match(line)
        if m_label:
            current_block = m_label.group(1)
            block_preds.setdefault(current_block, set())
            continue

        if current_block is None:
            continue

        for target in _BR_LABEL_RE.findall(line):
            block_preds.setdefault(target, set()).add(current_block)

        if " = phi " not in line:
            continue

        m_phi = _PHI_DEF_RE.match(line)
        if m_phi is None:
            continue
        phi_rows.append(
            {
                "block": current_block,
                "phi": m_phi.group(1),
                "incoming_preds": _PHI_INCOMING_PRED_RE.findall(line),
                "line": line,
            }
        )

    return flush_current_function()


def _safe_makedirs(path: str) -> None:
    dirname = os.path.dirname(path)
    if dirname:
        os.makedirs(dirname, exist_ok=True)


def _safe_write_text(path: str, text: str, *, encoding: str = "utf-8") -> None:
    try:
        _safe_makedirs(path)
        with open(path, "w", encoding=encoding) as f:
            f.write(text)
    except (AttributeError, FileNotFoundError, IsADirectoryError, OSError, PermissionError, TypeError, ValueError):
        pass


def _safe_write_binary(path: str, data: bytes) -> None:
    try:
        _safe_makedirs(path)
        with open(path, "wb") as f:
            f.write(data)
    except (AttributeError, FileNotFoundError, IsADirectoryError, OSError, PermissionError, TypeError, ValueError):
        pass


def _safe_apply_runtime_llvm_attrs(module) -> None:
    try:
        _apply_runtime_llvm_attrs(module)
    except (AttributeError, KeyError, RuntimeError, TypeError, ValueError) as exc:
        _safe_trace_debug(f"[Python LLVM] runtime attr policy skipped: {exc}")


def _safe_ensure_ny_main(builder) -> None:
    try:
        from builders.entry import ensure_ny_main as _ensure_ny_main
        _ensure_ny_main(builder)
    except (AttributeError, KeyError, RuntimeError, TypeError, ValueError) as exc:
        _safe_trace_debug(f"[Python LLVM] ensure_ny_main failed: {exc}")


def _safe_run_fast_ir_passes(mod, opt_level: int) -> None:
    try:
        pmb = llvm.create_pass_manager_builder()
        pmb.opt_level = int(opt_level)
        pmb.size_level = 0
        _apply_numeric_loop_pass_policy(pmb, opt_level)
        mpm = llvm.create_module_pass_manager()
        pmb.populate(mpm)
        mpm.run(mod)
    except (AttributeError, KeyError, RuntimeError, TypeError, ValueError) as exc:
        _safe_trace_debug(f"[Python LLVM] fast IR passes skipped: {exc}")


def _safe_dump_ir_text(ir_text: str, dump_path: Optional[str], verbose: bool) -> None:
    if dump_path:
        _safe_write_text(dump_path, ir_text)
        return
    if verbose:
        _safe_write_text(os.path.join("tmp", "nyash_harness.ll"), ir_text)


class NyashLLVMBuilder:
    """Main LLVM IR builder for Nyash MIR"""
    
    def __init__(self):
        # Initialize LLVM (llvm.initialize() is deprecated in newer llvmlite)
        # llvm.initialize()  # Removed - now handled automatically
        llvm.initialize_native_target()
        llvm.initialize_native_asmprinter()
        
        # Module and basic types
        self.module = ir.Module(name="nyash_module")
        self.i64 = ir.IntType(64)
        self.i32 = ir.IntType(32)
        self.i8 = ir.IntType(8)
        self.i1 = ir.IntType(1)
        self.i8p = self.i8.as_pointer()
        self.f64 = ir.DoubleType()
        self.void = ir.VoidType()
        
        # Value and block maps
        self.vmap: Dict[int, ir.Value] = {}  # value_id -> LLVM value
        self.bb_map: Dict[int, ir.Block] = {}  # block_id -> LLVM block
        
        # PHI deferrals for sealed block approach: (block_id, dst_vid, incoming)
        self.phi_deferrals: List[Tuple[int, int, List[Tuple[int, int]]]] = []
        # Predecessor map and per-block end snapshots
        self.preds: Dict[int, List[int]] = {}
        # Phase 132-P1: Legacy storage (replaced by FunctionLowerContext Box per-function)
        # These are now only used as fallback/backward compatibility
        self.block_end_values: Dict[int, Dict[int, ir.Value]] = {}
        # Definition map: value_id -> set(block_id) where the value is defined
        # Used as a lightweight lifetime hint to avoid over-localization
        self.def_blocks: Dict[int, set] = {}
        
        # Resolver for unified value resolution
        self.resolver = Resolver(self.vmap, self.bb_map)
        # P0-1: Connect builder's SSOT structures to resolver
        self.resolver.def_blocks = self.def_blocks
        self.resolver.block_end_values = self.block_end_values
        self.user_box_decls: List[Dict[str, Any]] = []
        self.enum_decls: List[Dict[str, Any]] = []
        self.typed_object_plans: List[Dict[str, Any]] = []
        self.call_arities: Dict[str, int] = {}
        self.ipo_callable_contracts_by_function: Dict[str, Dict[int, Dict[str, Any]]] = {}
        self.ipo_call_edge_contracts_by_function: Dict[str, Dict[int, Dict[str, Any]]] = {}

        # Statistics
        self.loop_count = 0
        # Heuristics for minor gated fixes
        self.current_function_name: Optional[str] = None
        self._last_substring_vid: Optional[int] = None
        # Phase 132-Post: PHI Management Box (replaces predeclared_ret_phis dict)
        from phi_manager import PhiManager
        self.phi_manager = PhiManager()
        # Legacy support for code that still uses predeclared_ret_phis
        self.predeclared_ret_phis: Dict[Tuple[int, int], ir.Instruction] = {}

    def apply_runtime_llvm_attrs(self) -> None:
        """Annotate known runtime helper declarations with conservative LLVM attrs."""
        _safe_apply_runtime_llvm_attrs(self.module)
        
    def build_from_mir(self, mir_json: Dict[str, Any]) -> str:
        """Build LLVM IR from MIR JSON"""
        builder_input = build_builder_input(mir_json, scan_call_arities)
        self.user_box_decls = builder_input.user_box_decls
        self.enum_decls = builder_input.enum_decls
        self.typed_object_plans = exact_object_plans(builder_input.typed_object_plans, builder_input.functions)
        self.resolver.typed_object_plans = self.typed_object_plans
        functions = builder_input.functions
        self.call_arities = builder_input.call_arities
        
        if not functions:
            # No functions - create dummy ny_main
            return self._create_dummy_main()
        
        # Pre-declare all functions with default i64 signature to allow cross-calls
        for func_data in functions:
            name = func_data.get("name", "unknown")
            # Derive arity:
            # - For method-like names (Class.method/N), include implicit 'me' by using len(params)
            # - Otherwise, prefer suffix '/N' when present; fallback to params length
            m = re.search(r"/(\d+)$", name)
            params_list = func_data.get("params", []) or []
            if "." in name:
                arity = len(params_list)
                # Dev fallback: when params missing for Box.method, use call-site arity
                if arity == 0:
                    arity = int(self.call_arities.get(name, 0) or 0)
            else:
                arity = int(m.group(1)) if m else len(params_list)
            if name == "ny_main":
                # Align with runtime expectation: ny_main returns i64
                fty = ir.FunctionType(self.i64, [])
            else:
                fty = ir.FunctionType(self.i64, [self.i64] * arity)
            exists = False
            for f in self.module.functions:
                if f.name == name:
                    exists = True
                    break
            if not exists:
                ir.Function(self.module, fty, name=name)
        
        # Process each function (finalize PHIs per function to avoid cross-function map collisions)
        for func_data in functions:
            self.lower_function(func_data)

        # Create ny_main wrapper if necessary (delegated builder; no legacy fallback)
        _safe_ensure_ny_main(self)

        # Apply a narrow runtime LLVM attribute policy after all helper
        # declarations are in place but before textual emission / parsing.
        self.apply_runtime_llvm_attrs()
        
        ir_text = str(self.module)
        # Optional IR dump to file for debugging
        _safe_dump_ir_text(ir_text, os.environ.get('NYASH_LLVM_DUMP_IR'), os.environ.get('NYASH_CLI_VERBOSE') == '1')
        return ir_text
    
    def _create_dummy_main(self) -> str:
        """Create dummy ny_main that returns 0"""
        ny_main_ty = ir.FunctionType(self.i64, [])
        ny_main = ir.Function(self.module, ny_main_ty, name="ny_main")
        block = ny_main.append_basic_block(name="entry")
        builder = ir.IRBuilder(block)
        builder.ret(ir.Constant(self.i32, 0))
        return str(self.module)
    
    def lower_function(self, func_data: Dict[str, Any]):
        """Lower a single MIR function to LLVM IR (delegated, no legacy fallback)."""
        try:
            from builders.function_lower import lower_function as _lower
            return _lower(self, func_data)
        except (AttributeError, KeyError, RuntimeError, TypeError, ValueError) as _e:
            _safe_trace_debug(f"[Python LLVM] lower_function failed: {_e}")
            # Always print traceback for debugging (Phase 21.1)
            import traceback
            traceback.print_exc(file=sys.stderr)
            raise


    def setup_phi_placeholders(self, blocks: List[Dict[str, Any]]):
        return _legacy_setup_phi_placeholders(self, blocks)
    
    def lower_block(self, bb: ir.Block, block_data: Dict[str, Any], func: ir.Function):
        return _legacy_lower_block(self, bb, block_data, func)
    
    def lower_instruction(self, builder: ir.IRBuilder, inst: Dict[str, Any], func: ir.Function):
        from builders.instruction_lower import lower_instruction as _li
        return _li(self, builder, inst, func)
    
    # NOTE: regular while lowering is implemented in
    # instructions/controlflow/while_.py::lower_while_regular and invoked
    # from NyashLLVMBuilder.lower_instruction(). This legacy helper is removed
    # to avoid divergence between two implementations.

    def _lower_instruction_list(self, builder: ir.IRBuilder, insts: List[Dict[str, Any]], func: ir.Function):
        """Lower a flat list of instructions using current builder and function.
        Structural guard: truncate at first terminator (ret/branch/jump) to keep IR valid.
        """
        # Sanitize: stop at first terminator in the MIR list
        effective: List[Dict[str, Any]] = []
        for it in insts:
            op = (it or {}).get('op')
            effective.append(it)
            if op in ('ret', 'branch', 'jump'):
                break
        for sub in effective:
            # If current block already has a terminator, stop lowering further instructions
            # to keep LLVM IR structurally valid. Any residuals should be split upstream.
            if builder.block is not None and builder.block.terminator is not None:
                break
            self.lower_instruction(builder, sub, func)
    
    def finalize_phis(self):
        return _legacy_finalize_phis(self)
    
    def compile_to_object(self, output_path: str):
        """Compile module to object file"""
        build_opts = resolve_build_options()
        ipo_summary = _summarize_ipo_contracts(
            self.ipo_callable_contracts_by_function,
            self.ipo_call_edge_contracts_by_function,
        )
        ipo_policy = _resolve_ipo_build_policy(ipo_summary, output_path=output_path)
        pgo_policy = _resolve_pgo_build_policy(output_path=output_path)
        # Create target machine
        target = llvm.Target.from_default_triple()
        target_machine = create_target_machine_for_target(
            target,
            opt_level=build_opts.opt_level,
        )
        _safe_trace_debug(
            f"[Python LLVM] opt-level={build_opts.opt_level} "
            f"lto_mode={ipo_policy.lto_mode} pgo_mode={ipo_policy.pgo_mode} "
            f"thin_candidates={ipo_policy.thinlto_import_candidate_count}"
        )
        
        # Compile
        self.apply_runtime_llvm_attrs()
        ir_text = str(self.module)
        # Optional IR dump for debugging (Phase 131-7)
        if os.environ.get('NYASH_LLVM_DUMP_IR') == '1':
            ir_dump_path = output_path.replace('.o', '.ll')
            _safe_write_text(ir_dump_path, ir_text)
            print(f"[llvm_builder] IR dumped to: {ir_dump_path}", file=sys.stderr)
        # Optional sanitize: drop any empty PHI rows (no incoming list) to satisfy IR parser.
        # Gate with NYASH_LLVM_SANITIZE_EMPTY_PHI=1. Additionally, auto-enable when harness is requested.
        if build_opts.sanitize_empty_phi:
            ir_text = _sanitize_empty_phi_rows(ir_text)
        mod = llvm.parse_assembly(ir_text)
        # Allow skipping verifier for iterative bring-up
        if build_opts.verify_ir:
            try:
                mod.verify()
            except (AttributeError, KeyError, RuntimeError, TypeError, ValueError):
                mismatch = _first_phi_verify_mismatch(ir_text)
                if mismatch is not None:
                    print(
                        (
                            "[llvm_builder/phi_verify] "
                            f"func={mismatch['function']} "
                            f"block={mismatch['block']} "
                            f"phi={mismatch['phi']} "
                            f"incoming={mismatch['incoming_count']} "
                            f"preds={mismatch['pred_count']} "
                            f"incoming_preds={mismatch['incoming_preds']} "
                            f"cfg_preds={mismatch['cfg_preds']} "
                            f"line='{mismatch['line']}'"
                        ),
                        file=sys.stderr,
                    )
                raise

        # PERF-only fast path: run standard LLVM module optimization passes before codegen.
        # Keep default behavior unchanged; this is gated by NYASH_LLVM_FAST=1.
        if build_opts.fast_ir_passes:
            _safe_run_fast_ir_passes(mod, build_opts.opt_level)

        companion_path = _thinlto_companion_path(output_path, ipo_policy)
        if companion_path is not None:
            _safe_write_binary(companion_path, mod.as_bitcode())
        pgo_manifest_path = _pgo_sidecar_path(output_path, pgo_policy)
        if pgo_manifest_path is not None:
            _safe_write_text(
                pgo_manifest_path,
                json.dumps(
                    {
                        "phase": pgo_policy.phase,
                        "producer": pgo_policy.producer,
                        "artifact": pgo_policy.artifact,
                        "exclusion": pgo_policy.exclusion,
                        "hotness_feed": pgo_policy.hotness_feed,
                    },
                    sort_keys=True,
                    indent=2,
                ),
            )
        
        # Generate object code
        obj = target_machine.emit_object(mod)
        
        # Write to file
        _safe_write_binary(output_path, obj)

def default_output_file():
    return os.path.join('tmp', 'nyash_llvm_py.o')


def parse_cli_args(argv):
    output_file = default_output_file()
    args = list(argv)
    dummy = False

    if not args:
        print("Usage: llvm_builder.py <input.mir.json> [-o output.o] | --dummy [-o output.o]")
        raise SystemExit(1)

    if "-o" in args:
        idx = args.index("-o")
        if idx + 1 < len(args):
            output_file = args[idx + 1]
            del args[idx:idx+2]

    if args and args[0] == "--dummy":
        dummy = True
        del args[0]

    input_file = None
    if not dummy:
        if not args:
            print("error: missing input MIR JSON (or use --dummy)", file=sys.stderr)
            raise SystemExit(2)
        input_file = args[0]

    return dummy, input_file, output_file


def ensure_output_dir(output_file):
    _safe_makedirs(output_file)


def load_input_mir_json(input_file):
    with open(input_file, 'r') as f:
        return json.load(f)


def build_dummy_object(output_file, builder=None):
    if builder is None:
        builder = NyashLLVMBuilder()
    ir_text = builder._create_dummy_main()
    trace_debug(f"[Python LLVM] Generated dummy IR:\n{ir_text}")
    ensure_output_dir(output_file)
    builder.compile_to_object(output_file)


def build_object_from_input_file(input_file, output_file, builder=None):
    if builder is None:
        builder = NyashLLVMBuilder()
    mir_json = load_input_mir_json(input_file)
    builder.build_from_mir(mir_json)
    trace_debug("[Python LLVM] Generated LLVM IR (see NYASH_LLVM_DUMP_IR or tmp/nyash_harness.ll)")
    ensure_output_dir(output_file)
    builder.compile_to_object(output_file)


def emit_cli_output(dummy, input_file, output_file):
    builder = NyashLLVMBuilder()
    if dummy:
        build_dummy_object(output_file, builder=builder)
    else:
        build_object_from_input_file(input_file, output_file, builder=builder)
    print(f"Compiled to {output_file}")


def main(argv=None):
    # CLI:
    #   llvm_builder.py <input.mir.json> [-o output.o]
    #   llvm_builder.py --dummy [-o output.o]
    dummy, input_file, output_file = parse_cli_args(sys.argv[1:] if argv is None else argv)
    emit_cli_output(dummy, input_file, output_file)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
