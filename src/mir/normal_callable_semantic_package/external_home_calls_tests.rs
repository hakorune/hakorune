//! Two source calls of one plugin method need two Invokes.
use super::*;

const CHILD: &str = "HAKO_TEST_PLUGIN_ROWS_CHILD";

/// Plugin selection reads the manifest of the working directory, so the check
/// runs in a child test process with its own directory.
#[test]
fn two_plugin_rows_may_not_claim_one_invoke() {
    if std::env::var_os(CHILD).is_some() {
        return check();
    }
    let scratch = tempfile::tempdir().expect("plugin configuration directory");
    let declarations = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("plugins/nyash-counter-plugin/nyash_box.toml");
    std::fs::copy(declarations, scratch.path().join("nyash_box.toml")).unwrap();
    std::fs::write(
        scratch.path().join("hako.toml"),
        "[libraries.counter]\nboxes = [\"CounterBox\"]\npath = \"counter.so\"\n\
         [libraries.counter.CounterBox]\ntype_id = 7\n\
         [libraries.counter.CounterBox.methods]\nbirth = { method_id = 0 }\n\
         inc = { method_id = 1 }\nget = { method_id = 2 }\nfini = { method_id = 4294967295 }\n",
    )
    .unwrap();
    let test = concat!(module_path!(), "::two_plugin_rows_may_not_claim_one_invoke");
    let output = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", test.split_once("::").unwrap().1, "--nocapture"])
        .current_dir(scratch.path())
        .env(CHILD, "1")
        .env("NYASH_DISABLE_PLUGINS", "0")
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned()
        + &String::from_utf8_lossy(&output.stderr);
    for line in text.lines().filter(|line| line.contains("PLUGIN_MUTATION")) {
        eprintln!("{line}");
    }
    assert!(
        output.status.success() && text.contains("1 passed"),
        "{text}"
    );
}

fn check() {
    let (completed, ledger) =
        crate::mir::builder::lexical_call_projection_document_completion_fixture(
            "static box Main { main() { local c = new CounterBox() c.inc() c.inc() return 0 } }",
        );
    let (key, module, ..) = completed.document_preflight_parts_for_test(false).unwrap();
    let function = &module.functions[&key];
    let owner = ledger.root_owner().unwrap();
    validate_external_call_fault_paths(&ledger, owner, function, None).expect("healthy calls");
    {
        let mut emissions = ledger.external_call_emissions.borrow_mut();
        let mut calls = emissions.iter_mut().filter(|(site, _)| {
            ledger
                .plugin_call_v1(owner, site.site())
                .is_some_and(|(call, _)| call.receiver_site.is_some())
        });
        let first = calls.next().expect("first inc").1.bindings.clone();
        let second = calls.next().expect("second inc").1;
        second.bindings = first;
    }
    let error = validate_external_call_fault_paths(&ledger, owner, function, None).unwrap_err();
    println!("PLUGIN_MUTATION\tshared-invoke\t{error}");
}
