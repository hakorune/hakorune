use super::*;
use crate::box_trait::IntegerBox;
use crate::runtime::weak_handles;
use std::sync::mpsc;
use std::thread;
use crate::runtime::object_identity::ObjectGeneration;

fn with_host_handle_policy_env<F: FnOnce()>(value: &str, f: F) {
    let _guard = test_host_handle_policy_lock().lock().expect("env lock");
    let prev = std::env::var("NYASH_HOST_HANDLE_ALLOC_POLICY").ok();
    std::env::set_var("NYASH_HOST_HANDLE_ALLOC_POLICY", value);
    f();
    if let Some(v) = prev {
        std::env::set_var("NYASH_HOST_HANDLE_ALLOC_POLICY", v);
    } else {
        std::env::remove_var("NYASH_HOST_HANDLE_ALLOC_POLICY");
    }
}

fn with_global_host_handles<F: FnOnce()>(f: F) {
    let _guard = test_host_handle_policy_lock()
        .lock()
        .expect("host handle lock");
    f();
}

fn int_box(value: i64) -> Arc<dyn NyashBox> {
    Arc::new(IntegerBox::new(value))
}

#[test]
fn host_handles_registry_lifo_reuses_dropped_handle() {
    with_host_handle_policy_env("lifo", || {
        let registry = Registry::new();
        let first = registry.alloc(int_box(1));
        registry.drop_handle(first);
        let second = registry.alloc(int_box(2));
        assert_eq!(second, first);
    });
}

#[test]
fn host_handles_registry_none_issues_fresh_handle_after_drop() {
    with_host_handle_policy_env("none", || {
        let registry = Registry::new();
        let first = registry.alloc(int_box(1));
        registry.drop_handle(first);
        let second = registry.alloc(int_box(2));
        assert!(second > first);
        assert_ne!(second, first);
    });
}

#[test]
fn object_handle_projection_preserves_raw_host_abi() {
    with_global_host_handles(|| {
        let raw = to_handle_arc(int_box(63));
        let handle = to_object_handle(raw).expect("non-zero object handle");

        assert_eq!(to_raw_handle(handle), raw);
        assert_eq!(ObjectHandle::new(0), None);

        drop_handle(raw);
    });
}

#[test]
fn live_host_handle_identity_is_legacy_generation() {
    with_global_host_handles(|| {
        let raw = to_handle_arc(int_box(74));
        let box_identity = identity(raw).expect("live host handle identity");

        assert_eq!(box_identity.handle().raw(), raw);
        assert_eq!(
            box_identity.generation(),
            ObjectGeneration::LEGACY_UNVERSIONED
        );

        drop_handle(raw);
        assert_eq!(identity(raw), None);
    });
}

#[test]
fn lease_identity_rejects_lifo_reuse_and_preserves_replacement() {
    with_host_handle_policy_env("lifo", || {
        let first = to_handle_text("first");
        let first_identity = capture_text_lease_identity(first).expect("first lease identity");
        drop_handle(first);

        let replacement = to_handle_text("replacement");
        let replacement_identity =
            capture_text_lease_identity(replacement).expect("replacement lease identity");
        assert_eq!(replacement, first);
        assert_ne!(
            first_identity.generation(),
            replacement_identity.generation()
        );
        assert!(!drop_if_lease_identity_matches(first_identity));
        assert_eq!(
            with_str_handle_ready(replacement, str::to_owned),
            Some("replacement".to_owned())
        );
        assert!(drop_if_lease_identity_matches(replacement_identity));
    });
}

#[test]
fn weak_and_stale_lease_reject_cross_thread_slot_reuse() {
    with_host_handle_policy_env("lifo", || {
        let original: Arc<dyn NyashBox> = Arc::new(StringBox::new("A"));
        let weak = weak_handles::to_handle_weak(Arc::downgrade(&original));
        let raw = to_handle_arc(original);
        let stale = capture_text_lease_identity(raw).expect("live lease identity for A");

        let (reused_tx, reused_rx) = mpsc::channel();
        thread::scope(|scope| {
            scope.spawn(move || {
                drop_handle(raw);
                let replacement = to_handle_arc(Arc::new(StringBox::new("B")));
                reused_tx.send(replacement).unwrap();
            });

            let replacement = reused_rx.recv().expect("worker registered B");
            assert_eq!(replacement, raw, "LIFO must reuse A's slot");
            assert_eq!(weak_handles::upgrade_weak_handle(weak), 0);
            weak_handles::drop_weak_handle(weak);
            assert!(!drop_if_lease_identity_matches(stale));
            assert_eq!(
                with_str_handle_ready(raw, str::to_owned).as_deref(),
                Some("B"),
            );
            drop_handle(replacement);
        });
    });
}

#[test]
fn with_object_handle_borrows_without_arc_clone_api() {
    with_global_host_handles(|| {
        let raw = to_handle_arc(int_box(85));
        let handle = to_object_handle(raw).expect("object handle");

        let got = with_object_handle(handle, |obj| {
            obj.and_then(|obj| obj.as_i64_fast())
                .expect("integer value")
        });
        assert_eq!(got, 85);

        drop_handle(raw);
    });
}

#[test]
fn identity_descriptor_reports_current_strong_root() {
    with_global_host_handles(|| {
        let raw = to_handle_arc(int_box(96));
        let descriptor = descriptor(raw).expect("identity descriptor");

        assert_eq!(descriptor.identity.handle().raw(), raw);
        assert_eq!(descriptor.root_visibility, RootVisibility::StrongRoot);
        assert_eq!(descriptor.fini_owner, FiniOwner::ObjectDrop);

        drop_handle(raw);
    });
}

#[test]
fn identity_snapshot_includes_live_handle() {
    with_global_host_handles(|| {
        let raw = to_handle_arc(int_box(107));
        let handle = to_object_handle(raw).expect("object handle");
        let snapshot = identity_snapshot();

        assert!(snapshot
            .iter()
            .any(|entry| entry.identity.handle() == handle));

        drop_handle(raw);
    });
}

#[test]
fn text_payload_handle_reads_without_arc_payload() {
    with_global_host_handles(|| {
        let raw = to_handle_text("arc-free-text");
        let got = with_str_handle(raw, |text| text.to_string());

        assert_eq!(got.as_deref(), Some("arc-free-text"));
        assert!(with_handle(raw, |obj| obj.is_none()));

        drop_handle(raw);
    });
}

#[test]
fn text_payload_get_materializes_compat_string_box() {
    with_global_host_handles(|| {
        let raw = to_handle_text("compat-text");
        let got = get(raw).expect("compat materialized string box");

        assert_eq!(got.as_str_fast(), Some("compat-text"));
        assert_eq!(got.type_name(), "StringBox");

        drop_handle(raw);
    });
}

#[test]
fn text_payload_identity_has_no_fini_owner() {
    with_global_host_handles(|| {
        let raw = to_handle_text("identity-text");
        let descriptor = descriptor(raw).expect("text identity descriptor");

        assert_eq!(descriptor.identity.handle().raw(), raw);
        assert_eq!(descriptor.root_visibility, RootVisibility::StrongRoot);
        assert_eq!(descriptor.fini_owner, FiniOwner::None);

        drop_handle(raw);
    });
}

#[test]
fn host_handle_identity_report_fields_are_explicit() {
    let fields = host_handle_identity_report_fields();

    assert!(fields.contains(&("external_host_abi_changed", "0")));
    assert!(fields.contains(&("object_handle_contract_used_by_host_handles", "1")));
    assert!(fields.contains(&(
        "dynamic_v2_lease_identity_generation",
        "slot_monotonic_nonwrapping"
    )));
    assert!(fields.contains(&("borrowed_access_preserved", "1")));
    assert!(fields.contains(&("host_handle_backing_arc_replaced", "0")));
    assert!(fields.contains(&("host_handle_text_payload_arc_replaced", "1")));
}
