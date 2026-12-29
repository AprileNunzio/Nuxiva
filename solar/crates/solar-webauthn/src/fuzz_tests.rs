use crate::{authdata, login, register};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn bytes(&mut self, max: usize) -> Vec<u8> {
        let len = (self.next() as usize) % max;
        (0..len).map(|_| self.next() as u8).collect()
    }

    fn b64(&mut self) -> String {
        const ALPHABET: &[u8] =
            b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_=+/";
        let len = (self.next() as usize) % 120;
        (0..len)
            .map(|_| char::from(ALPHABET[(self.next() as usize) % ALPHABET.len()]))
            .collect()
    }
}

const RP: &str = "solar.test";
const ORIGIN: &str = "https://solar.test:8181";

#[test]
fn random_bytes_never_panic_the_parsers() {
    let mut rng = Rng(0xdead_beef_cafe_f00d);
    for _ in 0..30_000 {
        let raw = rng.bytes(400);
        let _ = register::parse(&raw, RP, ORIGIN);
        let _ = login::parse(&raw, RP, ORIGIN);
        let _ = authdata::parse(&raw, RP);
    }
}

#[test]
fn structured_json_with_random_fields_never_panics() {
    let mut rng = Rng(0x0123_4567_89ab_cdef);
    for _ in 0..30_000 {
        let register_body = format!(
            r#"{{"id":"{}","clientDataJSON":"{}","attestationObject":"{}"}}"#,
            rng.b64(),
            rng.b64(),
            rng.b64()
        );
        let login_body = format!(
            r#"{{"id":"{}","clientDataJSON":"{}","authenticatorData":"{}","signature":"{}"}}"#,
            rng.b64(),
            rng.b64(),
            rng.b64(),
            rng.b64()
        );
        assert!(register::parse(register_body.as_bytes(), RP, ORIGIN).is_err());
        assert!(login::parse(login_body.as_bytes(), RP, ORIGIN).is_err());
    }
}
