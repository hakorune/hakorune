use std::path::Path;
use std::process::Command;

#[test]
fn counterbox_source_cleanup_reaches_mir_verification() {
    let scratch = tempfile::tempdir().expect("plugin configuration directory");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let source = root.join("apps/tests/phase29cc_plg03_counterbox_pilot_min.hako");
    std::fs::copy(
        root.join("plugins/nyash-counter-plugin/nyash_box.toml"),
        scratch.path().join("nyash_box.toml"),
    )
    .expect("CounterBox declarations");
    std::fs::write(
        scratch.path().join("hako.toml"),
        r#"
        [libraries.counter]
        boxes = ["CounterBox"]
        path = "counter.so"
        [libraries.counter.CounterBox]
        type_id = 7
        [libraries.counter.CounterBox.methods]
        birth = { method_id = 0 }
        inc = { method_id = 1 }
        get = { method_id = 2 }
        fini = { method_id = 4294967295 }
        "#,
    )
    .expect("select CounterBox");

    let output = Command::new(env!("CARGO_BIN_EXE_hakorune"))
        .current_dir(scratch.path())
        .env("NYASH_DISABLE_PLUGINS", "0")
        .env("HAKO_NYRT_PLUGIN_HOST", "off")
        .args(["--backend", "mir", "--verify", "--dump-mir"])
        .arg(source)
        .output()
        .expect("compile the CounterBox pilot source");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr),
    );
    let dump = String::from_utf8_lossy(&output.stdout);
    assert!(dump.contains("PluginInvoke") && dump.contains("role: Fini"), "{dump}");
}
