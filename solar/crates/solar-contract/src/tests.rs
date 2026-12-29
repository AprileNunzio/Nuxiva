use super::*;

const GOOD: &str = r#"{"id":"echo-demo","name_key":"plugin.echo.name","version":"1.0.2","contract":{"major":1,"minor":0},"kind":"tool","isolation":"wasm","digest":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa","capabilities":["read_project"],"tools":[{"name":"echo","description_key":"plugin.echo.tool","requires":"read_project"}]}"#;

#[test]
fn parses_valid_manifest() {
    let manifest = PluginManifest::parse(GOOD.as_bytes()).expect("valido");
    assert_eq!(manifest.id.as_str(), "echo-demo");
    assert!(manifest.tool("echo").is_some());
    assert_eq!(manifest.version.patch, 2);
}

#[test]
fn rejects_unknown_fields_and_oversize() {
    let extra = GOOD.replace("\"kind\"", "\"extra\":1,\"kind\"");
    assert!(PluginManifest::parse(extra.as_bytes()).is_err());
    let big = vec![b' '; MAX_MANIFEST_BYTES + 1];
    assert!(PluginManifest::parse(&big).is_err());
}

#[test]
fn rejects_tool_without_declared_capability() {
    let bad = GOOD.replace("\"requires\":\"read_project\"", "\"requires\":\"exec\"");
    assert!(PluginManifest::parse(bad.as_bytes()).is_err());
}

#[test]
fn network_requires_hosts() {
    let bad = GOOD.replace("[\"read_project\"]", "[\"read_project\",\"network\"]");
    assert!(PluginManifest::parse(bad.as_bytes()).is_err());
    let ok = GOOD
        .replace("[\"read_project\"]", "[\"read_project\",\"network\"]")
        .replace("\"tools\"", "\"hosts\":[\"api.example.com\"],\"tools\"");
    assert!(PluginManifest::parse(ok.as_bytes()).is_ok());
}

#[test]
fn rejects_bad_identifiers() {
    for id in ["Ab", "-ab", "a b c", "../x1"] {
        assert!(PluginId::parse(id).is_err());
    }
}

#[test]
fn window_enforces_range() {
    let window = ContractWindow::new(ContractVersion::new(1, 0), ContractVersion::new(1, 3))
        .expect("finestra");
    assert!(window.require(ContractVersion::new(1, 2)).is_ok());
    assert!(window.require(ContractVersion::new(2, 0)).is_err());
    assert!(ContractWindow::new(ContractVersion::new(2, 0), ContractVersion::new(1, 0)).is_err());
}

#[test]
fn capability_subset_logic() {
    let granted: CapabilitySet = [Capability::ReadProject, Capability::Network]
        .into_iter()
        .collect();
    let wanted = CapabilitySet::empty().with(Capability::ReadProject);
    assert!(wanted.is_subset_of(granted));
    assert!(
        !CapabilitySet::empty()
            .with(Capability::Exec)
            .is_subset_of(granted)
    );
    assert!(Capability::Exec.critical());
}

#[test]
fn data_root_default_and_custom() {
    assert_eq!(
        DataRoot::DocumentsDefault.resolve("C:\\Users\\a\\Documents\\"),
        "C:\\Users\\a\\Documents/Nuxiva"
    );
    assert!(DataRoot::custom("D:\\Dati\\Nuxiva").is_ok());
    assert!(DataRoot::custom("relativo/dir").is_err());
    assert!(DataRoot::custom("D:\\a\\..\\b").is_err());
    assert!(DataRoot::custom("D:\\a\u{202E}b").is_err());
    assert!(DataRoot::custom("").is_err());
}
