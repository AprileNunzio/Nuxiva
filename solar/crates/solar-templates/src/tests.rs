use std::collections::BTreeMap;

use solar_domain::{Label, SolarResult};

use crate::*;

#[derive(Default)]
struct Memory(BTreeMap<String, Vec<u8>>);

impl Sink for Memory {
    fn write(&mut self, path: &str, bytes: &[u8]) -> SolarResult<()> {
        self.0.insert(path.to_owned(), bytes.to_vec());
        Ok(())
    }
}

#[test]
fn every_builtin_profile_is_valid_and_consistent() {
    let all = catalog().expect("catalog");
    assert_eq!(all.len(), 8);
    let mut ids: Vec<&str> = all.iter().map(|(p, _)| p.id.as_str()).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 8);
    for (profile, skeleton) in &all {
        for command in [
            &profile.commands.build,
            &profile.commands.test,
            &profile.commands.run,
        ]
        .into_iter()
        .flatten()
        {
            if let Some(file) = &command.file {
                assert!(
                    skeleton.files.iter().any(|(p, _)| p == file),
                    "{} manca {file}",
                    profile.id
                );
            }
        }
        assert!(!skeleton.files.is_empty());
    }
}

#[test]
fn instantiation_substitutes_and_confines() {
    let (_, skeleton) = find("android-app").expect("find");
    let mut sink = Memory::default();
    let written =
        instantiate(&skeleton, &Label::parse("Mia App").expect("l"), &mut sink).expect("inst");
    assert_eq!(written, skeleton.files.len());
    assert!(String::from_utf8_lossy(&sink.0["settings.gradle.kts"]).contains("mia-app"));
    assert!(
        sink.0
            .keys()
            .all(|k| !k.starts_with('/') && !k.contains(".."))
    );
    let evil = Skeleton::from_static(&[("../x", "a")]);
    assert!(
        instantiate(
            &evil,
            &Label::parse("a").expect("l"),
            &mut Memory::default()
        )
        .is_err()
    );
    let huge = Skeleton {
        files: vec![("a".to_owned(), "x".repeat(300_000))],
    };
    assert!(
        instantiate(
            &huge,
            &Label::parse("a").expect("l"),
            &mut Memory::default()
        )
        .is_err()
    );
    assert!(find("nope").is_err());
}

#[test]
fn hostile_manifests_are_rejected() {
    let base =
        "schema_version = 1\nid = \"x\"\nname_key = \"solar.profile.x\"\nlanguages = [\"rust\"]\n";
    assert!(parse_profile(base).is_ok());
    for extra in [
        "[commands]\nbuild = { capability = \"RunShell\", file = \"a.sh\" }\n",
        "[commands]\nbuild = { capability = \"RunScript\", file = \"../a.sh\" }\n",
        "[commands]\nbuild = { capability = \"RunScript\", file = \"/a.sh\" }\n",
        "[permissions]\nnetwork = [\"evil host\"]\n",
        "[permissions]\nnetwork = [\"a..b\"]\n",
        "[artifacts]\noutputs = [\"../../x\"]\n",
        "[toolchain]\nrequires = [{ id = \"node\", version = \"1; rm\" }]\n",
        "unknown = 1\n",
    ] {
        assert!(parse_profile(&format!("{base}{extra}")).is_err(), "{extra}");
    }
    assert!(parse_profile(&base.replace("schema_version = 1", "schema_version = 2")).is_err());
    assert!(parse_profile(&base.replace("solar.profile.x", "evil.x")).is_err());
    assert!(parse_profile(&"a".repeat(20_000)).is_err());
}
