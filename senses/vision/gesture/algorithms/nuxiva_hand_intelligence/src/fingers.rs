use nuxiva_gesture_core::{Hand, Handedness, Joint, Point};
use serde::{Deserialize, Serialize};

/// Individual anatomical finger identifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Finger {
    Thumb,
    Index,
    Middle,
    Ring,
    Pinky,
}

impl Finger {
    pub const ALL: [Self; 5] = [
        Self::Thumb,
        Self::Index,
        Self::Middle,
        Self::Ring,
        Self::Pinky,
    ];

    #[must_use]
    pub const fn joints(self) -> (Joint, Joint, Joint, Joint) {
        match self {
            Self::Thumb => (
                Joint::ThumbCmc,
                Joint::ThumbMcp,
                Joint::ThumbIp,
                Joint::ThumbTip,
            ),
            Self::Index => (
                Joint::IndexMcp,
                Joint::IndexPip,
                Joint::IndexDip,
                Joint::IndexTip,
            ),
            Self::Middle => (
                Joint::MiddleMcp,
                Joint::MiddlePip,
                Joint::MiddleDip,
                Joint::MiddleTip,
            ),
            Self::Ring => (
                Joint::RingMcp,
                Joint::RingPip,
                Joint::RingDip,
                Joint::RingTip,
            ),
            Self::Pinky => (
                Joint::PinkyMcp,
                Joint::PinkyPip,
                Joint::PinkyDip,
                Joint::PinkyTip,
            ),
        }
    }
}

/// Per-finger kinematic state extracted from 21 3D hand landmarks.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FingerState {
    pub finger: Finger,
    /// `0.0` = fully curled into palm, `1.0` = fully extended.
    pub extension: f32,
    /// Mean flexion angle in radians (`0.0` = straight, larger = bent).
    pub curl_rad: f32,
    /// Normalized distance from this fingertip to the thumb tip (`0.0` for thumb).
    pub pinch_distance: f32,
    pub extended: bool,
    pub tip: Point,
}

/// Complete kinematic snapshot of a single detected hand.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HandKinematics {
    pub handedness: Handedness,
    pub palm_scale: f32,
    pub fingers: [FingerState; 5],
    /// Normalized gaps between adjacent fingertips: (Thumb-Index, Index-Middle, Middle-Ring, Ring-Pinky).
    pub spreads: [f32; 4],
    pub extended_count: u8,
    pub is_pinching: bool,
    pub is_open_palm: bool,
    pub is_fist: bool,
}

impl HandKinematics {
    #[must_use]
    pub const fn finger(&self, finger: Finger) -> FingerState {
        let [thumb, index, middle, ring, pinky] = self.fingers;
        match finger {
            Finger::Thumb => thumb,
            Finger::Index => index,
            Finger::Middle => middle,
            Finger::Ring => ring,
            Finger::Pinky => pinky,
        }
    }
}

fn dist3(a: Point, b: Point) -> f32 {
    let dx = a.x - b.x;
    let dy = a.y - b.y;
    let dz = a.z - b.z;
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn joint_bend_rad(a: Point, b: Point, c: Point) -> f32 {
    let v1 = (a.x - b.x, a.y - b.y, a.z - b.z);
    let v2 = (c.x - b.x, c.y - b.y, c.z - b.z);
    let n1 = (v1.0 * v1.0 + v1.1 * v1.1 + v1.2 * v1.2).sqrt();
    let n2 = (v2.0 * v2.0 + v2.1 * v2.1 + v2.2 * v2.2).sqrt();
    if n1 < 1e-6 || n2 < 1e-6 {
        return 0.0;
    }
    let cos_theta = ((v1.0 * v2.0 + v1.1 * v2.1 + v1.2 * v2.2) / (n1 * n2)).clamp(-1.0, 1.0);
    // Straight finger has angle pi between (a-b) and (c-b), so bend = pi - angle.
    (core::f32::consts::PI - cos_theta.acos()).max(0.0)
}

fn compute_finger(hand: &Hand, finger: Finger, palm_scale: f32) -> FingerState {
    let (j0, j1, j2, j3) = finger.joints();
    let p0 = hand.at(j0);
    let p1 = hand.at(j1);
    let p2 = hand.at(j2);
    let tip = hand.at(j3);
    let wrist = hand.at(Joint::Wrist);
    let thumb_tip = hand.at(Joint::ThumbTip);

    let bend1 = joint_bend_rad(p0, p1, p2);
    let bend2 = joint_bend_rad(p1, p2, tip);
    let curl_rad = f32::midpoint(bend1, bend2);

    // Combine straightness (low curl) and tip-to-wrist reach relative to base joint.
    let straight_score = (1.0 - (curl_rad / (core::f32::consts::FRAC_PI_2 * 1.1))).clamp(0.0, 1.0);
    let reach_ratio = if dist3(wrist, p0) > 1e-5 {
        (dist3(wrist, tip) / dist3(wrist, p0) - 0.85).clamp(0.0, 1.0)
    } else {
        straight_score
    };
    let extension = (0.65 * straight_score + 0.35 * reach_ratio).clamp(0.0, 1.0);
    let pinch_distance = if matches!(finger, Finger::Thumb) {
        0.0
    } else {
        dist3(thumb_tip, tip) / palm_scale
    };

    FingerState {
        finger,
        extension,
        curl_rad,
        pinch_distance,
        extended: extension >= 0.55,
        tip,
    }
}

/// Analyze a 21-landmark [`Hand`] into per-finger states, spreads, and high-level posture flags.
#[must_use]
pub fn analyze_hand(hand: &Hand) -> HandKinematics {
    let wrist = hand.at(Joint::Wrist);
    let middle_mcp = hand.at(Joint::MiddleMcp);
    let palm_scale = dist3(wrist, middle_mcp).max(1e-4);

    let thumb = compute_finger(hand, Finger::Thumb, palm_scale);
    let index = compute_finger(hand, Finger::Index, palm_scale);
    let middle = compute_finger(hand, Finger::Middle, palm_scale);
    let ring = compute_finger(hand, Finger::Ring, palm_scale);
    let pinky = compute_finger(hand, Finger::Pinky, palm_scale);

    let fingers = [thumb, index, middle, ring, pinky];
    let spreads = [
        dist3(thumb.tip, index.tip) / palm_scale,
        dist3(index.tip, middle.tip) / palm_scale,
        dist3(middle.tip, ring.tip) / palm_scale,
        dist3(ring.tip, pinky.tip) / palm_scale,
    ];

    let mut extended_count: u8 = 0;
    for f in fingers {
        if f.extended {
            extended_count = extended_count.saturating_add(1);
        }
    }

    let is_pinching = index.pinch_distance < 0.38;
    let is_open_palm = extended_count == 5 && !is_pinching;
    let is_fist = extended_count == 0;

    HandKinematics {
        handedness: hand.handedness,
        palm_scale,
        fingers,
        spreads,
        extended_count,
        is_pinching,
        is_open_palm,
        is_fist,
    }
}
