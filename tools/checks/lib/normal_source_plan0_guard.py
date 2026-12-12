#!/usr/bin/env python3
"""Keep source policy and compatibility transport outside MIR lowering."""

import re
from pathlib import Path


ROOT = Path(__file__).resolve().parents[3]
MIR = ROOT / "src/mir"
PLAN = MIR / "compiler/normal_source_plan"


def production_source(path: Path) -> str:
    source = path.read_text().split("#[cfg(test)]", 1)[0]
    return re.sub(r"(?m)^\s*//[^\n]*", "", source)


def require(text: str, pattern: str, label: str) -> None:
    if not re.search(pattern, text, re.MULTILINE):
        raise AssertionError(label)


def main() -> None:
    origin = production_source(PLAN / "compatibility_origin.rs")
    policy = production_source(PLAN / "parser_bound_policy.rs")
    rejection = production_source(PLAN / "rejection.rs")
    registry = (MIR / "compiler/module_registry.in.rs").read_text()
    facade = (MIR / "mod.rs").read_text()

    require(registry, r"^pub\(crate\) mod normal_source_plan;$", "source plan belongs to the compiler")
    require(facade, r"^pub\(crate\) use compiler::normal_source_plan;$", "MIR exposes the source-plan module")

    require(policy, r"fn require_static_main_v1\(\s*main_box_is_static:\s*bool,?\s*\)"
            r"\s*->\s*Result<\(\),\s*NormalSourcePlanErrorV1>",
            "Main policy consumes the parser's static flag and returns a typed rejection")
    require(policy, r"Err\(NormalSourcePlanErrorV1::MainMustBeStatic\)",
            "a non-static Main keeps its named rejection")
    require(rejection, r"enum NormalSourcePlanErrorV1\s*\{[^}]*\bMainMustBeStatic\b",
            "MainMustBeStatic belongs to the source-plan rejection type")
    if re.search(r"\b(?:ASTNode|NyashParser)\b", policy):
        raise AssertionError("the static Main policy must use the parser's fact without reopening source")

    require(origin, r"fn issue\(\s*ast:\s*ASTNode,\s*reason:\s*NormalCallableTransformCompatibilityV1,?\s*\)",
            "compatibility origin carries the owned AST and its existing reason")
    require(origin, r"if !matches!\(ast,\s*ASTNode::Program\s*\{\s*\.\.\s*\}\)\s*\{\s*"
            r"return Err\(NormalCallableCompatibilityOriginErrorV1::ExpectedProgramRoot\)",
            "compatibility origin rejects non-Program input before carrying it")
    require(origin, r"(?s)#\[derive\(Debug\)\]\s+pub\(crate\) struct "
            r"NormalCallableCompatibilityOriginV1\s*\{[^}]*_seal:\s*NormalCallableCompatibilityOriginSealV1",
            "compatibility origin is sealed and move-only")
    if re.search(r"\bimpl\s+(?:Clone|Copy)\s+for\s+NormalCallableCompatibilityOriginV1\b", origin):
        raise AssertionError("compatibility origin must remain move-only")

    forbidden = re.compile(
        r"\b(?:MirBuilder|MirInstruction|MirModule|MirType|ValueId|compile_with_source|"
        r"build_module|retry|fallback|reclassify|into_ast)\b|crate::(?:runner|runtime)\b|"
        r"\.clone\s*\(|ASTNode::Program\s*\{\s*statements:"
    )
    for name, source in (("compatibility origin", origin), ("Main policy", policy), ("rejection", rejection)):
        match = forbidden.search(source)
        if match:
            raise AssertionError(f"{name} gained authority through {match.group()!r}")

    print("normal-source-plan0: parser-bound Main policy and move-only compatibility origin")


if __name__ == "__main__":
    main()
