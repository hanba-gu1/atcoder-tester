use serde::Serialize;

#[derive(Serialize)]
pub struct CargoToml {
    pub package: Package,
    pub bin: Vec<Bin>,
}
#[derive(Serialize)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub edition: String,
}
#[derive(Serialize)]
pub struct Bin {
    pub name: String,
    pub path: String,
}
