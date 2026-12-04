#[derive(Debug, Clone, Copy)]
pub struct Material {
    pub id: &'static str,
    pub young_mpa: f64,
    pub yield_mpa: f64,
    pub ultimate_mpa: f64,
    pub density: f64,
}

pub const MATERIALS: [Material; 8] = [
    Material {
        id: "steel_s235",
        young_mpa: 210_000.0,
        yield_mpa: 235.0,
        ultimate_mpa: 360.0,
        density: 7850.0,
    },
    Material {
        id: "steel_s355",
        young_mpa: 210_000.0,
        yield_mpa: 355.0,
        ultimate_mpa: 470.0,
        density: 7850.0,
    },
    Material {
        id: "aluminium_6061_t6",
        young_mpa: 69_000.0,
        yield_mpa: 240.0,
        ultimate_mpa: 290.0,
        density: 2700.0,
    },
    Material {
        id: "stainless_austenitic",
        young_mpa: 193_000.0,
        yield_mpa: 210.0,
        ultimate_mpa: 520.0,
        density: 8000.0,
    },
    Material {
        id: "titanium_grade5",
        young_mpa: 114_000.0,
        yield_mpa: 880.0,
        ultimate_mpa: 950.0,
        density: 4430.0,
    },
    Material {
        id: "wood_softwood_c24",
        young_mpa: 11_000.0,
        yield_mpa: 24.0,
        ultimate_mpa: 24.0,
        density: 420.0,
    },
    Material {
        id: "plastic_pla",
        young_mpa: 3_500.0,
        yield_mpa: 50.0,
        ultimate_mpa: 55.0,
        density: 1250.0,
    },
    Material {
        id: "plastic_abs",
        young_mpa: 2_300.0,
        yield_mpa: 40.0,
        ultimate_mpa: 44.0,
        density: 1050.0,
    },
];

#[derive(Debug, Clone, Copy)]
pub struct BoltClass {
    pub id: &'static str,
    pub yield_mpa: f64,
    pub ultimate_mpa: f64,
    pub shear_factor: f64,
}

pub const BOLT_CLASSES: [BoltClass; 5] = [
    BoltClass {
        id: "4.6",
        yield_mpa: 240.0,
        ultimate_mpa: 400.0,
        shear_factor: 0.6,
    },
    BoltClass {
        id: "5.8",
        yield_mpa: 400.0,
        ultimate_mpa: 500.0,
        shear_factor: 0.5,
    },
    BoltClass {
        id: "8.8",
        yield_mpa: 640.0,
        ultimate_mpa: 800.0,
        shear_factor: 0.6,
    },
    BoltClass {
        id: "10.9",
        yield_mpa: 900.0,
        ultimate_mpa: 1000.0,
        shear_factor: 0.5,
    },
    BoltClass {
        id: "12.9",
        yield_mpa: 1080.0,
        ultimate_mpa: 1200.0,
        shear_factor: 0.5,
    },
];

pub const STRESS_AREA_MM2: [(&str, f64); 10] = [
    ("M3", 5.03),
    ("M4", 8.78),
    ("M5", 14.2),
    ("M6", 20.1),
    ("M8", 36.6),
    ("M10", 58.0),
    ("M12", 84.3),
    ("M16", 157.0),
    ("M20", 245.0),
    ("M24", 353.0),
];

pub const PARTIAL_BOLT: f64 = 1.25;
pub const TENSION_FACTOR: f64 = 0.9;
pub const DEFAULT_SAFETY_TARGET: f64 = 1.5;
pub const DEFAULT_DEFLECTION_RATIO: f64 = 250.0;

pub const LENGTH_MM: (f64, f64) = (0.1, 100_000.0);
pub const LOAD_N: (f64, f64) = (0.0, 1.0e9);
pub const COUNT: (f64, f64) = (1.0, 1000.0);

#[must_use]
pub fn material(id: &str) -> Option<Material> {
    MATERIALS.iter().copied().find(|m| m.id == id)
}

#[must_use]
pub fn bolt_class(id: &str) -> Option<BoltClass> {
    BOLT_CLASSES.iter().copied().find(|c| c.id == id)
}

#[must_use]
pub fn stress_area(size: &str) -> Option<f64> {
    STRESS_AREA_MM2
        .iter()
        .find(|(name, _)| *name == size)
        .map(|(_, area)| *area)
}
