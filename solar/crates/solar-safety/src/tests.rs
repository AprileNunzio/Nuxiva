use super::*;

fn controller() -> SafetyController {
    SafetyController::new(Envelope {
        max_speed_mm_s: 250,
        max_force_dn: 50,
        workspace: Region {
            min: [-500, -500, 0],
            max: [500, 500, 800],
        },
        forbidden: vec![Region {
            min: [-50, -50, 0],
            max: [50, 50, 300],
        }],
        max_commands_per_s: 3,
    })
}

fn command(target: [i32; 3], speed: u32, force: u32) -> MotionCommand {
    MotionCommand {
        target,
        speed_mm_s: speed,
        force_dn: force,
    }
}

#[test]
fn watchdog_stops_on_silence_and_needs_a_physical_reset() {
    let mut dog = Watchdog::new(100, 0);
    assert_eq!(dog.state(50), MotionState::Enabled);
    dog.feed(90);
    assert_eq!(dog.state(180), MotionState::Enabled);
    assert_eq!(dog.state(500), MotionState::Stopped);
    dog.feed(501);
    assert_eq!(dog.state(502), MotionState::Stopped);
    assert!(dog.reset_physical(false, 600).is_err());
    assert_eq!(dog.state(601), MotionState::Stopped);
    dog.reset_physical(true, 700).expect("reset");
    assert_eq!(dog.state(701), MotionState::Enabled);
    dog.trigger_stop();
    assert_eq!(dog.state(702), MotionState::Stopped);
}

#[test]
fn controller_enforces_every_limit_independently_of_the_planner() {
    let mut safety = controller();
    assert!(safety.check(&command([100, 100, 100], 200, 10), 0).is_ok());
    assert!(safety.check(&command([100, 100, 100], 300, 10), 1).is_err());
    assert!(safety.check(&command([100, 100, 100], 200, 80), 2).is_err());
    assert!(safety.check(&command([900, 0, 0], 100, 10), 1_100).is_err());
    assert!(safety.check(&command([0, 0, 100], 100, 10), 1_101).is_err());
    assert!(safety.check(&command([0, 0, 250], 100, 10), 1_102).is_err());
    assert!(safety.check(&command([0, 0, 400], 100, 10), 2_200).is_ok());
}

#[test]
fn new_skills_walk_the_full_gate_before_touching_reality() {
    let mut skills = SkillRegistry::new(3);
    skills.propose("afferra-tazza").expect("proposta");
    assert!(skills.propose("afferra-tazza").is_err());
    assert!(skills.authorize_real_run("afferra-tazza", true).is_err());
    assert!(skills.approve("afferra-tazza", "anna").is_err());
    for _ in 0..3 {
        skills
            .record_simulation("afferra-tazza", true)
            .expect("sim");
    }
    assert_eq!(
        skills.state("afferra-tazza"),
        Some(SkillState::SimulationPassed)
    );
    assert!(skills.activate("afferra-tazza").is_err());
    assert!(skills.approve("afferra-tazza", "").is_err());
    skills
        .approve("afferra-tazza", "anna")
        .expect("approvazione");
    skills.activate("afferra-tazza").expect("attiva");
    assert!(skills.authorize_real_run("afferra-tazza", false).is_err());
    assert!(skills.authorize_real_run("afferra-tazza", true).is_ok());
    skills.set_autonomy(Autonomy::Limited);
    assert!(skills.authorize_real_run("afferra-tazza", false).is_ok());
    skills.set_autonomy(Autonomy::Observe);
    assert!(skills.authorize_real_run("afferra-tazza", true).is_err());
    skills.suspend("afferra-tazza").expect("sospesa");
    skills.set_autonomy(Autonomy::Limited);
    assert!(skills.authorize_real_run("afferra-tazza", true).is_err());
}

#[test]
fn a_failed_simulation_resets_progress() {
    let mut skills = SkillRegistry::new(2);
    skills.propose("s1").expect("proposta");
    skills.record_simulation("s1", true).expect("sim");
    skills.record_simulation("s1", false).expect("sim");
    skills.record_simulation("s1", true).expect("sim");
    skills.record_simulation("s1", true).expect("sim");
    assert_eq!(skills.state("s1"), Some(SkillState::Candidate));
    assert!(skills.record_simulation("ghost", true).is_err());
    assert!(skills.propose("").is_err());
}
