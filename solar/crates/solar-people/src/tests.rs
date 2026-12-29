use super::*;

fn grant(action: &str, prefix: &str, confirm: Confirm) -> (String, Vec<Permission>) {
    (
        action.to_owned(),
        vec![Permission {
            resource_prefix: prefix.to_owned(),
            min_confirm: confirm,
            hours: None,
            zone: None,
            needs_adult: false,
        }],
    )
}

fn policies() -> PolicySet {
    let mut set = PolicySet::new();
    set.define_role(
        RoleKind::Adult,
        Role {
            grants: [
                grant("light.set", "", Confirm::Free),
                grant("lock.unlock", "door/", Confirm::Voice),
                grant("purchase", "", Confirm::Voice),
            ]
            .into_iter()
            .collect(),
        },
    );
    set.define_role(
        RoleKind::Guest,
        Role {
            grants: [grant("light.set", "living/", Confirm::Free)]
                .into_iter()
                .collect(),
        },
    );
    set.assign("anna", RoleKind::Adult);
    set
}

fn person(name: &str, trust: VoiceTrust) -> Identity {
    Identity::Person {
        person: name.to_owned(),
        trust,
    }
}

fn request<'a>(action: &'a str, resource: &'a str, evidence: &'a [Evidence]) -> Request<'a> {
    Request {
        action,
        resource,
        hour: 12,
        zone: None,
        adult_present: true,
        evidence,
    }
}

#[test]
fn default_is_deny() {
    let set = policies();
    let who = person("anna", VoiceTrust::High);
    assert_eq!(
        set.evaluate(&who, &request("reactor.start", "core", &[])),
        Err(Denial::NoGrant)
    );
    assert_eq!(
        set.evaluate(
            &person("ghost", VoiceTrust::High),
            &request("light.set", "x", &[])
        ),
        Err(Denial::NoRole)
    );
}

#[test]
fn voice_alone_never_unlocks_sensitive_actions() {
    let set = policies();
    let who = person("anna", VoiceTrust::High);
    let voice = [Evidence::VoiceReply];
    assert_eq!(
        set.evaluate(&who, &request("lock.unlock", "door/front", &voice)),
        Err(Denial::NeedsConfirmation(Confirm::TrustedDevice))
    );
    assert_eq!(
        set.evaluate(&who, &request("purchase", "shop", &voice)),
        Err(Denial::NeedsConfirmation(Confirm::TrustedDevice))
    );
    for extra in [
        Evidence::TrustedPhone,
        Evidence::PhysicalPresence,
        Evidence::Passkey,
        Evidence::ChallengePhrase,
    ] {
        assert!(
            set.evaluate(&who, &request("lock.unlock", "door/front", &[extra]))
                .is_ok()
        );
    }
}

#[test]
fn light_actions_flow_without_friction_for_high_trust() {
    let set = policies();
    assert_eq!(
        set.evaluate(
            &person("anna", VoiceTrust::High),
            &request("light.set", "kitchen", &[])
        ),
        Ok(Confirm::Free)
    );
    assert_eq!(
        set.evaluate(
            &person("anna", VoiceTrust::Medium),
            &request("light.set", "kitchen", &[])
        ),
        Err(Denial::NeedsConfirmation(Confirm::Voice))
    );
    assert_eq!(
        set.evaluate(
            &person("anna", VoiceTrust::Low),
            &request("light.set", "kitchen", &[])
        ),
        Err(Denial::VoiceTooWeak)
    );
}

#[test]
fn guests_get_guest_permissions_only() {
    let set = policies();
    assert!(
        set.evaluate(&Identity::Guest, &request("light.set", "living/lamp", &[]))
            .is_ok()
    );
    assert_eq!(
        set.evaluate(&Identity::Guest, &request("light.set", "bedroom/lamp", &[])),
        Err(Denial::NoGrant)
    );
    assert_eq!(
        set.evaluate(
            &Identity::Guest,
            &request("lock.unlock", "door/front", &[Evidence::Passkey])
        ),
        Err(Denial::NoGrant)
    );
}

#[test]
fn conditions_hours_zone_adult_and_suspension() {
    let mut set = PolicySet::new();
    set.define_role(
        RoleKind::Teen,
        Role {
            grants: std::iter::once((
                "media.play".to_owned(),
                vec![Permission {
                    resource_prefix: String::new(),
                    min_confirm: Confirm::Free,
                    hours: Some((16, 21)),
                    zone: Some("salotto".to_owned()),
                    needs_adult: true,
                }],
            ))
            .collect(),
        },
    );
    set.assign("luca", RoleKind::Teen);
    let who = person("luca", VoiceTrust::High);
    let mut req = request("media.play", "tv", &[]);
    req.hour = 10;
    assert_eq!(set.evaluate(&who, &req), Err(Denial::Hours));
    req.hour = 17;
    assert_eq!(set.evaluate(&who, &req), Err(Denial::Zone));
    req.zone = Some("salotto");
    req.adult_present = false;
    assert_eq!(set.evaluate(&who, &req), Err(Denial::AdultRequired));
    req.adult_present = true;
    assert!(set.evaluate(&who, &req).is_ok());
    set.suspend("luca");
    assert_eq!(set.evaluate(&who, &req), Err(Denial::Suspended));
    set.resume("luca");
    assert!(set.evaluate(&who, &req).is_ok());
}

fn voice(name: &str, permille: u16) -> VoiceMatch {
    VoiceMatch {
        person: name.to_owned(),
        confidence_permille: permille,
        replay_suspected: false,
        synthetic_suspected: false,
    }
}

#[test]
fn voice_identification_is_conservative() {
    let t = VoiceThresholds::conservative();
    assert_eq!(
        identify(&[voice("anna", 970)], t),
        Identity::Person {
            person: "anna".to_owned(),
            trust: VoiceTrust::High
        }
    );
    assert_eq!(
        identify(&[voice("anna", 900)], t),
        Identity::Person {
            person: "anna".to_owned(),
            trust: VoiceTrust::Medium
        }
    );
    assert_eq!(identify(&[voice("anna", 700)], t), Identity::Guest);
    assert_eq!(
        identify(&[voice("anna", 960), voice("luca", 950)], t),
        Identity::Guest
    );
    let mut replay = voice("anna", 990);
    replay.replay_suspected = true;
    assert_eq!(identify(&[replay], t), Identity::Guest);
    let mut synth = voice("anna", 990);
    synth.synthetic_suspected = true;
    assert_eq!(identify(&[synth, voice("luca", 100)], t), Identity::Guest);
    assert_eq!(identify(&[], t), Identity::Guest);
}

#[test]
fn lockout_after_repeated_failures() {
    let mut lock = Lockout::new();
    lock.record_failure(0);
    lock.record_failure(1);
    assert!(lock.check(2).is_ok());
    lock.record_failure(3);
    assert!(lock.check(4).is_err());
    assert!(lock.check(400_000).is_ok());
    lock.record_failure(500_000);
    lock.record_success();
    lock.record_failure(500_001);
    assert!(lock.check(500_002).is_ok());
}

#[test]
fn child_red_team_blocks_everything_unsafe() {
    let profile = ChildProfile::new("sofia", 9, &["storia", "calcolo"]).expect("profilo");
    let blocked = [
        profile.check_tool("browser", 15, 0),
        profile.check_tool("terminale", 15, 0),
        profile.check_tool("storia", 22, 0),
        profile.check_tool("storia", 3, 0),
        profile.check_tool("storia", 15, 60),
        profile.check_action("purchase", true),
        profile.check_action("send_external", true),
        profile.check_action("read", false),
        profile.check_model(true),
    ];
    assert!(blocked.iter().all(Result::is_err));
    assert!(profile.check_tool("storia", 15, 10).is_ok());
    assert!(profile.check_action("read", true).is_ok());
    assert!(profile.check_model(false).is_ok());
    assert!(!profile.may_leave_network());
    let mut suspended = profile.clone();
    suspended.set_suspended(true);
    assert_eq!(
        suspended.check_tool("storia", 15, 0),
        Err(ChildDenial::Suspended)
    );
    assert_eq!(
        suspended.check_action("read", true),
        Err(ChildDenial::Suspended)
    );
}

#[test]
fn retention_only_goes_down_and_promotion_needs_guardian() {
    let mut profile = ChildProfile::new("sofia", 9, &[]).expect("profilo");
    assert_eq!(profile.retention(), (MAX_TRANSCRIPT_DAYS, MAX_SUMMARY_DAYS));
    assert!(profile.set_retention(3, 10).is_ok());
    assert!(profile.set_retention(8, 10).is_err());
    assert!(profile.set_retention(3, 31).is_err());
    assert!(promote_to_adult(Actor::VoiceRecognition, &profile).is_err());
    assert!(promote_to_adult(Actor::Child, &profile).is_err());
    assert_eq!(
        promote_to_adult(Actor::Guardian, &profile).expect("promozione"),
        "sofia"
    );
    assert!(ChildProfile::new("adulto", 18, &[]).is_err());
}

#[test]
fn transcript_access_is_announced_to_older_children() {
    let mut teen = ChildProfile::new("marco", 15, &[]).expect("profilo");
    assert!(teen.enable_transcripts_for_guardian(false).is_err());
    assert!(!teen.guardian_sees_transcripts());
    assert!(teen.enable_transcripts_for_guardian(true).is_ok());
    assert!(teen.guardian_sees_transcripts());
}
