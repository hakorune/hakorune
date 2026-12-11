//! Using specification models (skeleton)

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageKind {
    Package,
    Dylib,
}

impl PackageKind {
    pub fn from_str(s: &str) -> Self {
        match s {
            "dylib" => PackageKind::Dylib,
            _ => PackageKind::Package,
        }
    }
}

#[derive(Debug, Clone)]
pub struct UsingPackage {
    pub kind: PackageKind,
    pub path: String,
    pub main: Option<String>,
    pub bid: Option<String>,
}
