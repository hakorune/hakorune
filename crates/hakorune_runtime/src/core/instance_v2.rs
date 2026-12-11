/*!
 * Nyash Instance System v2 - Simplified Box Instance Implementation
 *
 * 🎯 Phase 9.78d: 簡素化InstanceBox統一実装
 * Everything is Box哲学に基づく統一オブジェクト指向システム
 *
 * 🔄 設計方針: trait objectによる完全統一
 * - すべてのBox型を同じように扱う
 * - Option<T>による柔軟性
 * - レガシー負債の完全削除
 */

use crate::box_trait::{BoolBox, BoxBase, BoxCore, NyashBox, SharedNyashBox, StringBox};
use crate::value::NyashValue;
use std::any::Any;
use std::collections::HashMap;
use std::fmt::{Debug, Display};
use std::sync::{Arc, Mutex};

/// Opaque method data supplied by the caller that interprets the method.
type InstanceMethod = Arc<dyn Any + Send + Sync>;

/// 🎯 簡素化InstanceBox - すべてのBox型を統一管理
#[derive(Debug)]
pub struct InstanceBox {
    /// クラス名（StringBox, MyUserBox等統一）
    pub class_name: String,

    /// 統一フィールド管理（レガシーfields削除）
    pub fields_ng: Arc<Mutex<HashMap<String, NyashValue>>>,

    /// メソッド定義（ユーザー定義時のみ使用、ビルトインは空）
    pub methods: Arc<HashMap<String, InstanceMethod>>,

    /// 🏭 統一内容 - すべてのBox型を同じように扱う
    pub inner_content: Option<Box<dyn NyashBox>>,

    /// Box基底 + ライフサイクル管理
    base: BoxBase,
    finalized: Arc<Mutex<bool>>,

    /// Shared box-valued fields kept outside `fields_ng` so object identity stays stable.
    pub box_fields: Arc<Mutex<HashMap<String, SharedNyashBox>>>,
    /// Fast-path storage for declared fields, indexed by declaration order.
    declared_field_index: Arc<HashMap<String, usize>>,
    declared_field_values: Arc<Mutex<Vec<NyashValue>>>,
    /// Last-hit cache for NyashValue-backed field lookup.
    field_lookup_cache: Arc<Mutex<Option<(String, NyashValue)>>>,
    init_field_order: Vec<String>,
    weak_fields_union: std::collections::HashSet<String>,
    declared_weak_fields: Arc<crate::runtime::weak_field::DeclaredWeakFieldStore>,
    in_finalization: Arc<Mutex<bool>>,
}

impl Clone for InstanceBox {
    fn clone(&self) -> Self {
        Self {
            class_name: self.class_name.clone(),
            fields_ng: Arc::clone(&self.fields_ng), // Shared reference
            methods: Arc::clone(&self.methods),
            inner_content: None,  // inner_content cannot be cloned (Box<dyn>)
            base: BoxBase::new(), // Fresh base for clone
            finalized: Arc::clone(&self.finalized),
            box_fields: Arc::clone(&self.box_fields),
            declared_field_index: Arc::clone(&self.declared_field_index),
            declared_field_values: Arc::clone(&self.declared_field_values),
            field_lookup_cache: Arc::clone(&self.field_lookup_cache),
            init_field_order: self.init_field_order.clone(),
            weak_fields_union: self.weak_fields_union.clone(),
            declared_weak_fields: Arc::clone(&self.declared_weak_fields),
            in_finalization: Arc::clone(&self.in_finalization),
        }
    }
}

impl InstanceBox {
    /// 🎯 統一コンストラクタ - すべてのBox型対応
    pub fn from_any_box(class_name: String, inner: Box<dyn NyashBox>) -> Self {
        let schema_fingerprint = format!("runtime-builtin:{class_name}");
        Self {
            class_name,
            fields_ng: Arc::new(Mutex::new(HashMap::new())),
            methods: Arc::new(HashMap::new()), // ビルトインは空、ユーザー定義時は設定
            inner_content: Some(inner),        // 統一内包
            base: BoxBase::new(),
            finalized: Arc::new(Mutex::new(false)),
            box_fields: Arc::new(Mutex::new(HashMap::new())),
            declared_field_index: Arc::new(HashMap::new()),
            declared_field_values: Arc::new(Mutex::new(Vec::new())),
            field_lookup_cache: Arc::new(Mutex::new(None)),
            init_field_order: Vec::new(),
            weak_fields_union: std::collections::HashSet::new(),
            declared_weak_fields: Arc::new(
                crate::runtime::weak_field::DeclaredWeakFieldStore::new(Arc::new(
                    crate::runtime::weak_field::DeclaredFieldLayout::new(
                        schema_fingerprint,
                        Vec::new(),
                    ),
                )),
            ),
            in_finalization: Arc::new(Mutex::new(false)),
        }
    }

    /// ユーザー定義Box専用コンストラクタ
    pub fn from_declaration(
        class_name: String,
        fields: Vec<String>,
        methods: HashMap<String, InstanceMethod>,
    ) -> Self {
        let schema_fingerprint = format!("runtime-names-only:{class_name}");
        Self::from_typed_declaration(
            class_name,
            fields.into_iter().map(|field| (field, false)).collect(),
            schema_fingerprint,
            methods,
        )
    }

    pub fn from_typed_declaration(
        class_name: String,
        fields: Vec<(String, bool)>,
        schema_fingerprint: String,
        methods: HashMap<String, InstanceMethod>,
    ) -> Self {
        // Invalidate caches for this class since methods layout may change between runs
        crate::runtime::cache_versions::bump_version(&format!("BoxRef:{}", class_name));
        let layout = Arc::new(crate::runtime::weak_field::DeclaredFieldLayout::new(
            schema_fingerprint,
            fields.clone(),
        ));
        let field_names = fields
            .iter()
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>();
        let mut field_map = HashMap::new();
        // Value fields are initialized in `fields_ng`; box-valued fields populate
        // `box_fields` only when a real handle is assigned.
        for (field, is_weak) in &fields {
            if !is_weak {
                field_map.insert(field.clone(), NyashValue::Null);
            }
        }
        let declared_field_index = Arc::new(
            field_names
                .iter()
                .enumerate()
                .map(|(idx, field)| (field.clone(), idx))
                .collect(),
        );

        Self {
            class_name,
            fields_ng: Arc::new(Mutex::new(field_map)),
            methods: Arc::new(methods),
            inner_content: None, // ユーザー定義は内包Boxなし
            base: BoxBase::new(),
            finalized: Arc::new(Mutex::new(false)),
            box_fields: Arc::new(Mutex::new(HashMap::new())),
            declared_field_index,
            declared_field_values: Arc::new(Mutex::new(vec![NyashValue::Null; field_names.len()])),
            field_lookup_cache: Arc::new(Mutex::new(None)),
            init_field_order: field_names,
            weak_fields_union: fields
                .iter()
                .filter_map(|(name, is_weak)| is_weak.then_some(name.clone()))
                .collect(),
            declared_weak_fields: Arc::new(
                crate::runtime::weak_field::DeclaredWeakFieldStore::new(layout),
            ),
            in_finalization: Arc::new(Mutex::new(false)),
        }
    }

    /// 🔄 レガシー互換性メソッド - 段階移行用
    pub fn new(class_name: String, fields: Vec<String>, methods: HashMap<String, InstanceMethod>) -> Self {
        Self::from_declaration(class_name, fields, methods)
    }

    /// 🔄 レガシー互換性 - 高度なfiniシステムを簡素化して対応
    pub fn new_with_box_info(
        class_name: String,
        fields: Vec<String>,
        methods: HashMap<String, InstanceMethod>,
        init_field_order: Vec<String>,
        weak_fields: Vec<String>,
    ) -> Self {
        let weak_set = weak_fields
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>();
        let mut instance = Self::from_typed_declaration(
            class_name.clone(),
            fields
                .into_iter()
                .map(|field| {
                    let is_weak = weak_set.contains(&field);
                    (field, is_weak)
                })
                .collect(),
            format!("runtime-legacy-weak:{class_name}"),
            methods,
        );
        // レガシー互換：init順序とweak fieldsを設定
        instance.init_field_order = init_field_order;
        instance.weak_fields_union = weak_fields.into_iter().collect();
        instance
    }

    pub fn declared_weak_fields(&self) -> &Arc<crate::runtime::weak_field::DeclaredWeakFieldStore> {
        &self.declared_weak_fields
    }

    /// 🎯 統一フィールドアクセス（NyashValue版）
    pub fn get_field_ng(&self, field_name: &str) -> Option<NyashValue> {
        if self
            .declared_weak_fields
            .layout()
            .field_index(field_name)
            .is_some_and(|index| {
                self.declared_weak_fields
                    .layout()
                    .field(index)
                    .is_some_and(|field| {
                        field.kind == crate::runtime::weak_field::DeclaredFieldKind::Weak
                    })
            })
        {
            return None;
        }
        if let Some(&idx) = self.declared_field_index.get(field_name) {
            if let Some(value) = self.declared_field_values.lock().unwrap().get(idx).cloned() {
                *self.field_lookup_cache.lock().unwrap() =
                    Some((field_name.to_owned(), value.clone()));
                return Some(value);
            }
        }

        if let Some((cached_field, cached_value)) = self.field_lookup_cache.lock().unwrap().as_ref()
        {
            if cached_field == field_name {
                return Some(cached_value.clone());
            }
        }

        let value = self.fields_ng.lock().unwrap().get(field_name).cloned();
        if let Some(value) = value.clone() {
            *self.field_lookup_cache.lock().unwrap() = Some((field_name.to_owned(), value));
        }
        value
    }

    fn invalidate_field_lookup_cache(&self) {
        self.field_lookup_cache.lock().unwrap().take();
    }

    /// 🎯 統一フィールド設定（NyashValue版）
    pub fn set_field_ng(&self, field_name: String, value: NyashValue) -> Result<(), String> {
        if self
            .declared_weak_fields
            .layout()
            .field_index(&field_name)
            .is_some_and(|index| {
                self.declared_weak_fields
                    .layout()
                    .field(index)
                    .is_some_and(|field| {
                        field.kind == crate::runtime::weak_field::DeclaredFieldKind::Weak
                    })
            })
        {
            return Err(format!(
                "[type/weak_field_contract_runtime_bypass] field={field_name}"
            ));
        }
        if let Some(&idx) = self.declared_field_index.get(field_name.as_str()) {
            if let Some(slot) = self.declared_field_values.lock().unwrap().get_mut(idx) {
                *slot = value.clone();
            }
        }
        self.box_fields.lock().unwrap().remove(&field_name);
        self.fields_ng.lock().unwrap().insert(field_name, value);
        self.invalidate_field_lookup_cache();
        Ok(())
    }

    /// 動的フィールド追加（GlobalBox用）
    pub fn set_field_dynamic(&self, field_name: String, value: NyashValue) {
        if let Some(&idx) = self.declared_field_index.get(field_name.as_str()) {
            if let Some(slot) = self.declared_field_values.lock().unwrap().get_mut(idx) {
                *slot = value.clone();
            }
        }
        self.box_fields.lock().unwrap().remove(&field_name);
        self.fields_ng.lock().unwrap().insert(field_name, value);
        self.invalidate_field_lookup_cache();
    }

    /// メソッド定義を取得
    pub fn get_method<T: Any>(&self, method_name: &str) -> Option<&T> {
        self.methods.get(method_name)?.downcast_ref()
    }

    /// メソッドが存在するかチェック
    pub fn has_method(&self, method_name: &str) -> bool {
        self.methods.contains_key(method_name)
    }

    /// メソッド動的追加（GlobalBox用）
    pub fn add_method<T: Any + Send + Sync>(
        &mut self,
        method_name: String,
        method: T,
    ) -> Result<(), String> {
        Arc::make_mut(&mut self.methods).insert(method_name, Arc::new(method));
        Ok(())
    }

    /// 🎯 統一初期化処理
    pub fn init(&mut self, _args: &[Box<dyn NyashBox>]) -> Result<(), String> {
        match &self.inner_content {
            Some(_) => Ok(()), // ビルトイン・プラグインは初期化済み
            None => {
                // ユーザー定義のinit実行（インタープリター側で実装）
                // TODO: インタープリター統合時に実装
                Ok(())
            }
        }
    }

    /// 🎯 統一解放処理
    pub fn fini(&self) -> Result<(), String> {
        let mut finalized = self.finalized.lock().unwrap();
        if *finalized {
            return Ok(()); // 既に解放済み
        }

        // フィールドクリア
        self.fields_ng.lock().unwrap().clear();
        self.box_fields.lock().unwrap().clear();
        self.declared_field_values.lock().unwrap().clear();
        self.declared_weak_fields.clear_all();
        self.invalidate_field_lookup_cache();

        *finalized = true;
        if crate::config::env::cli_verbose_enabled() {
            let ring0 = crate::runtime::get_global_ring0();
            ring0.log.debug(&format!(
                "🎯 fini(): Instance {} (ID: {}) finalized",
                self.class_name, self.base.id
            ));
        }
        Ok(())
    }

    /// 解放済みかチェック
    pub fn is_finalized(&self) -> bool {
        *self.finalized.lock().unwrap()
    }

    pub fn field_names(&self) -> Vec<String> {
        let mut name_set = std::collections::BTreeSet::new();
        name_set.extend(
            self.declared_weak_fields
                .layout()
                .fields
                .iter()
                .map(|field| field.diagnostic_name.clone()),
        );
        name_set.extend(self.fields_ng.lock().unwrap().keys().cloned());
        name_set.extend(self.box_fields.lock().unwrap().keys().cloned());
        let mut names: Vec<_> = name_set.into_iter().collect();
        names.sort();
        names
    }

    pub fn field_count(&self) -> usize {
        self.field_names().len()
    }

    /// レガシー互換：get_field（SharedNyashBoxを返す）
    pub fn get_field(&self, field_name: &str) -> Option<SharedNyashBox> {
        if let Some(value) = self.box_fields.lock().unwrap().get(field_name) {
            return Some(Arc::clone(value));
        }

        let nyash_value = self.get_field_ng(field_name)?;
        let boxed = nyash_value.to_box().ok()?;
        let guard = boxed.lock().ok()?;
        Some(Arc::from(guard.clone_box()))
    }

    /// レガシー互換：set_field（SharedNyashBoxを受け取る）
    pub fn set_field(&self, field_name: &str, value: SharedNyashBox) -> Result<(), String> {
        self.fields_ng.lock().unwrap().remove(field_name);
        self.box_fields
            .lock()
            .unwrap()
            .insert(field_name.to_string(), value);
        self.invalidate_field_lookup_cache();
        Ok(())
    }
}

/// 🎯 統一NyashBoxトレイト実装
impl NyashBox for InstanceBox {
    fn to_string_box(&self) -> StringBox {
        StringBox::new(format!("<{} instance #{}>", self.class_name, self.base.id))
    }

    fn equals(&self, other: &dyn NyashBox) -> BoolBox {
        if let Some(other_instance) = other.as_any().downcast_ref::<InstanceBox>() {
            BoolBox::new(self.base.id == other_instance.base.id)
        } else {
            BoolBox::new(false)
        }
    }

    fn type_name(&self) -> &'static str {
        // 内包Boxがあれば、その型名を返す（ビルトインBox用）
        if let Some(inner) = &self.inner_content {
            inner.type_name()
        } else {
            // ユーザー定義Boxの場合はclass_nameを使用したいが、
            // &'static strを要求されているので一時的に"InstanceBox"を返す
            // TODO: type_nameの戻り値型をStringに変更することを検討
            "InstanceBox"
        }
    }

    fn clone_box(&self) -> Box<dyn NyashBox> {
        Box::new(InstanceBox {
            class_name: self.class_name.clone(),
            fields_ng: Arc::clone(&self.fields_ng),
            methods: Arc::clone(&self.methods),
            inner_content: self.inner_content.as_ref().map(|inner| inner.clone_box()),
            base: self.base.clone(),
            finalized: Arc::clone(&self.finalized),
            box_fields: Arc::clone(&self.box_fields),
            declared_field_index: Arc::clone(&self.declared_field_index),
            declared_field_values: Arc::clone(&self.declared_field_values),
            field_lookup_cache: Arc::clone(&self.field_lookup_cache),
            init_field_order: self.init_field_order.clone(),
            weak_fields_union: self.weak_fields_union.clone(),
            declared_weak_fields: Arc::clone(&self.declared_weak_fields),
            in_finalization: Arc::clone(&self.in_finalization),
        })
    }

    fn share_box(&self) -> Box<dyn NyashBox> {
        // TODO: 正しいshare_boxセマンティクス実装
        self.clone_box()
    }
}

impl BoxCore for InstanceBox {
    fn box_id(&self) -> u64 {
        self.base.id
    }

    fn parent_type_id(&self) -> Option<std::any::TypeId> {
        self.base.parent_type_id
    }

    fn fmt_box(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "<{} instance #{}>", self.class_name, self.base.id)
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl Display for InstanceBox {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.fmt_box(f)
    }
}

// ===== Tests =====

#[cfg(test)]
mod tests {
    use super::*;
    use crate::box_trait::{IntegerBox, NyashBox};
    use std::sync::Arc;
    type SharedNyashBox = Arc<dyn NyashBox>;

    #[test]
    fn test_from_any_box_creation() {
        let string_box = Box::new(crate::box_trait::StringBox::new("hello"));
        let instance = InstanceBox::from_any_box("StringBox".to_string(), string_box);

        assert_eq!(instance.class_name, "StringBox");
        assert!(instance.inner_content.is_some());
        assert!(instance.methods.is_empty()); // ビルトインは空
    }

    // InstanceBox creation test（declared fields remain observable through the unified stores）.
    #[test]
    fn test_from_declaration_creation() {
        let fields = vec!["x".to_string(), "y".to_string()];
        let methods = HashMap::from([("read".to_string(), Arc::new(17_i64) as InstanceMethod)]);
        let mut instance = InstanceBox::from_declaration("Point".to_string(), fields, methods);
        let before = instance.clone();
        instance.add_method("read".to_string(), 42_i64).unwrap();

        assert_eq!(before.get_method::<i64>("read"), Some(&17));
        assert_eq!(instance.get_method::<i64>("read"), Some(&42));
        assert!(instance.get_method::<String>("read").is_none());

        assert_eq!(instance.class_name, "Point");
        assert!(instance.inner_content.is_none()); // ユーザー定義は内包なし
                                                   // フィールドが初期化されているかチェック
        assert!(instance.get_field("x").is_some());
        assert!(instance.get_field("y").is_some());
    }

    #[test]
    fn test_field_lookup_cache_does_not_return_stale_value_after_set_field_ng() {
        let instance = InstanceBox::from_declaration(
            "TestBox".to_string(),
            vec!["value".to_string()],
            HashMap::new(),
        );

        assert!(matches!(
            instance.get_field_ng("value"),
            Some(NyashValue::Null)
        ));
        assert!(matches!(
            instance.get_field_ng("value"),
            Some(NyashValue::Null)
        ));

        instance
            .set_field_ng("value".to_string(), NyashValue::Integer(42))
            .unwrap();

        assert!(matches!(
            instance.get_field_ng("value"),
            Some(NyashValue::Integer(42))
        ));
        assert!(matches!(
            instance.get_field_ng("value"),
            Some(NyashValue::Integer(42))
        ));
    }

    #[test]
    fn declared_weak_field_rejects_ordinary_storage_bypass() {
        let instance = InstanceBox::from_typed_declaration(
            "Node".to_string(),
            vec![("parent".to_string(), true), ("value".to_string(), false)],
            "node-schema".to_string(),
            HashMap::new(),
        );

        let error = instance
            .set_field_ng("parent".to_string(), NyashValue::Null)
            .expect_err("weak fields must not enter ordinary storage");
        assert!(error.contains("[type/weak_field_contract_runtime_bypass]"));
        assert_eq!(instance.get_field_ng("parent"), None);
        assert!(instance.field_names().contains(&"parent".to_string()));
    }

    // Box-valued field test（identity-preserving path）.
    #[test]
    fn test_field_operations() {
        let instance = InstanceBox::from_declaration(
            "TestBox".to_string(),
            vec!["value".to_string()],
            HashMap::new(),
        );

        // フィールド設定
        let int_box: SharedNyashBox = Arc::new(IntegerBox::new(42));
        instance.set_field("value", int_box.clone()).unwrap();

        // フィールド取得
        let field_value = instance.get_field("value").unwrap();
        if let Some(int_box) = field_value.as_any().downcast_ref::<IntegerBox>() {
            assert_eq!(int_box.value, 42);
        } else {
            panic!("Expected IntegerBox");
        }
    }

    #[test]
    fn test_box_field_names_join_declared_and_box_only_fields() {
        let instance = InstanceBox::from_declaration(
            "TestBox".to_string(),
            vec!["declared".to_string()],
            HashMap::new(),
        );
        let refcell: SharedNyashBox = Arc::from(Box::new(
            crate::boxes::ref_cell_box::RefCellBox::new(Box::new(IntegerBox::new(9))),
        ) as Box<dyn NyashBox>);
        instance
            .set_field("payload", refcell)
            .expect("box field set");

        assert_eq!(
            instance.field_names(),
            vec!["declared".to_string(), "payload".to_string()]
        );
        assert_eq!(instance.field_count(), 2);
    }

    #[test]
    fn test_unified_approach() {
        // ビルトインBox
        let string_instance = InstanceBox::from_any_box(
            "StringBox".to_string(),
            Box::new(crate::box_trait::StringBox::new("test")),
        );

        // ユーザー定義Box
        let user_instance = InstanceBox::from_declaration(
            "MyBox".to_string(),
            vec!["field1".to_string()],
            HashMap::new(),
        );

        // どちらも同じ型として扱える！
        let instances: Vec<InstanceBox> = vec![string_instance, user_instance];

        for instance in instances {
            if crate::config::env::cli_verbose_enabled() {
                let ring0 = crate::runtime::get_global_ring0();
                ring0
                    .log
                    .debug(&format!("Instance: {}", instance.class_name));
            }
            // すべて Box<dyn NyashBox> として統一処理可能
            let _box_ref: &dyn NyashBox = &instance;
        }
    }
}
