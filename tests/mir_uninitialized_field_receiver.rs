use std::path::Path;
use std::process::Command;

#[test]
fn uninitialized_field_receiver_keeps_its_named_refusal_in_all_four_cli_stages() {
    let scratch = tempfile::tempdir().expect("CLI output directory");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root.join("tests/mir_snapshots/uninitialized_field_receiver.hako");
    let output_dir = scratch.path();
    let public_json = output_dir.join("public.json");
    let physical_program = output_dir.join("physical.json");
    let exe = output_dir.join("program");
    let stages = [
        ("dump", vec!["--dump-mir"]),
        (
            "public JSON",
            vec!["--emit-mir-json", public_json.to_str().unwrap()],
        ),
        (
            "physical program",
            vec![
                "--dump-mir",
                "--dump-physical-program",
                physical_program.to_str().unwrap(),
                "--emit-exe-nyrt",
                output_dir.to_str().unwrap(),
            ],
        ),
        (
            "EXE",
            vec![
                "--dump-mir",
                "--emit-exe",
                exe.to_str().unwrap(),
                "--emit-exe-nyrt",
                output_dir.to_str().unwrap(),
            ],
        ),
    ];
    for (stage, args) in stages {
        let output = Command::new(env!("CARGO_BIN_EXE_hakorune"))
            .current_dir(root)
            .env("NYASH_DISABLE_PLUGINS", "1")
            .args(["--backend", "mir", "--verify"])
            .args(args)
            .arg(&source)
            .output()
            .expect("run the normal source CLI");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert_eq!(output.status.code(), Some(1), "{stage}: {stderr}");
        assert!(output.stdout.is_empty(), "{stage} emitted stdout");
        assert!(
            stderr
                .lines()
                .any(|line| line.contains("MIR compilation error:")
                    && line.contains(
                        "[freeze:contract][ordinary-new/borrowed-result/source-not-i64]"
                    )),
            "{stage}: {stderr}"
        );
    }
    assert!(!public_json.exists() && !physical_program.exists() && !exe.exists());
}
