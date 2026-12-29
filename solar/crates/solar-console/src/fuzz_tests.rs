use crate::http::parse_request;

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
}

const VALID: &[u8] = b"POST /api/users HTTP/1.1\r\nHost: x\r\nOrigin: https://x\r\nX-Session: abc\r\nX-Csrf-Token: t\r\nContent-Length: 5\r\n\r\nhello";

#[test]
fn random_bytes_never_panic_the_request_parser() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _ in 0..50_000 {
        let _ = parse_request(&rng.bytes(600));
    }
}

#[test]
fn mutated_valid_requests_never_panic() {
    let mut rng = Rng(0x1234_5678_9abc_def1);
    for _ in 0..50_000 {
        let mut raw = VALID.to_vec();
        for _ in 0..=(rng.next() % 6) {
            let at = (rng.next() as usize) % raw.len();
            match rng.next() % 3 {
                0 => raw[at] = rng.next() as u8,
                1 => {
                    raw.remove(at);
                }
                _ => raw.insert(at, rng.next() as u8),
            }
        }
        let _ = parse_request(&raw);
    }
}

#[test]
fn oversized_and_malformed_lengths_are_rejected() {
    let big = format!("POST / HTTP/1.1\r\nContent-Length: {}\r\n\r\n", usize::MAX);
    assert!(parse_request(big.as_bytes()).is_err());
    assert!(parse_request(&vec![b'a'; 100_000]).is_err());
}
