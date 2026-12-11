#[cfg(test)]
mod tests {
    use hakorune_runtime::runtime::type_registry::{known_methods_for, resolve_slot_by_name};

    #[test]
    fn type_registry_resolves_core_slots() {
        // MapBox
        assert_eq!(resolve_slot_by_name("MapBox", "size", 0), Some(200));
        assert_eq!(resolve_slot_by_name("MapBox", "len", 0), Some(201));
        assert_eq!(resolve_slot_by_name("MapBox", "has", 1), Some(202));
        assert_eq!(resolve_slot_by_name("MapBox", "get", 1), Some(203));
        assert_eq!(resolve_slot_by_name("MapBox", "set", 2), Some(204));
        assert_eq!(resolve_slot_by_name("MapBox", "delete", 1), Some(205));
        assert_eq!(resolve_slot_by_name("MapBox", "remove", 1), Some(205));
        assert_eq!(resolve_slot_by_name("MapBox", "keys", 0), Some(206));
        assert_eq!(resolve_slot_by_name("MapBox", "values", 0), Some(207));
        assert_eq!(resolve_slot_by_name("MapBox", "clear", 0), Some(208));
        assert_eq!(resolve_slot_by_name("MapBox", "length", 0), Some(200));
        // ArrayBox
        assert_eq!(resolve_slot_by_name("ArrayBox", "get", 1), Some(100));
        assert_eq!(resolve_slot_by_name("ArrayBox", "set", 2), Some(101));
        assert_eq!(resolve_slot_by_name("ArrayBox", "length", 0), Some(102));
        assert_eq!(resolve_slot_by_name("ArrayBox", "len", 0), Some(102));
        assert_eq!(resolve_slot_by_name("ArrayBox", "size", 0), Some(102));
        assert_eq!(resolve_slot_by_name("ArrayBox", "clear", 0), Some(105));
        assert_eq!(resolve_slot_by_name("ArrayBox", "remove", 1), Some(112));
        assert_eq!(resolve_slot_by_name("ArrayBox", "insert", 2), Some(113));
        // StringBox
        assert_eq!(resolve_slot_by_name("StringBox", "len", 0), Some(300));
        assert_eq!(resolve_slot_by_name("StringBox", "size", 0), Some(300));
        assert_eq!(resolve_slot_by_name("StringBox", "substr", 2), Some(301));
        assert_eq!(resolve_slot_by_name("StringBox", "find", 1), Some(303));
        assert_eq!(resolve_slot_by_name("StringBox", "find", 2), Some(303));
        assert_eq!(resolve_slot_by_name("String", "size", 0), Some(300));
        assert_eq!(resolve_slot_by_name("String", "find", 2), Some(303));

        // Known methods listing should include representative entries
        let mm = known_methods_for("MapBox").expect("map methods");
        assert!(mm.contains(&"size"));
        assert!(mm.contains(&"length"));
        assert!(mm.contains(&"get"));
        assert!(mm.contains(&"set"));
    }

    #[test]
    fn mapbox_keys_values_return_arrays() {
        // Direct Box-level test (not via VM): keys()/values() should return ArrayBox
        use hakorune_runtime::box_trait::{IntegerBox, StringBox};
        use hakorune_runtime::boxes::map_box::MapBox;

        let map = MapBox::new();
        map.set(Box::new(StringBox::new("a")), Box::new(IntegerBox::new(1)));
        map.set(Box::new(StringBox::new("b")), Box::new(IntegerBox::new(2)));

        let keys = map.keys();
        let values = map.values();
        assert_eq!(keys.type_name(), "ArrayBox");
        assert_eq!(values.type_name(), "ArrayBox");
    }
}
