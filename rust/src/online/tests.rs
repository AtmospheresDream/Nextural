use super::{public, shared, sign, signed};
use ed25519_compact::{KeyPair, Seed};

fn pair(seed: u8) -> (KeyPair, [u8; 32]) {
    let pair = KeyPair::from_seed(Seed::new([seed; 32]));
    let key = *pair.pk;
    (pair, key)
}

#[test]
fn either_of_two_keys_is_enough_and_no_other_is() {
    let ((one, first), (_, second), (_, third)) = (pair(1), pair(2), pair(3));
    let signature = *one.sk.sign(b"text", None);
    assert!(signed(b"text", &signature, &[first]));
    assert!(signed(b"text", &signature, &[second, first]));
    assert!(!signed(b"text", &signature, &[second, third]));
    assert!(!signed(b"text", &signature, &[]));
    assert!(!signed(b"Text", &signature, &[first]));
    assert!(!signed(b"", &signature, &[first]));
}

#[test]
fn every_changed_bit_of_the_signature_is_refused() {
    let (one, key) = pair(1);
    let signature = *one.sk.sign(b"text", None);
    for byte in 0..signature.len() {
        for bit in 0..8 {
            let mut other = signature;
            if let Some(b) = other.get_mut(byte) {
                *b ^= 1 << bit;
            }
            assert!(!signed(b"text", &other, &[key]), "{byte} {bit}");
        }
    }
}

#[test]
fn keys_that_sign_everything_are_refused() {
    let one = std::array::from_fn(|i| u8::from(i == 0));
    let signature = std::array::from_fn(|i| u8::from(i == 0));
    assert!(!signed(b"text", &[0; 64], &[[0; 32]]));
    assert!(!signed(b"text", &signature, &[one]));
}

#[test]
fn a_key_pair_signs_and_two_pairs_share_one_secret() {
    let (one, two, three) = ([1; 32], [2; 32], [3; 32]);
    let first = public(&one).unwrap_or_default();
    let second = public(&two).unwrap_or_default();
    let signature = sign(&one, b"text").unwrap_or([0; 64]);
    assert!(signed(b"text", &signature, &[first]));
    assert!(!signed(b"text", &signature, &[second]));
    let secret = shared(&one, &second).unwrap_or_default();
    assert_eq!(Some(secret), shared(&two, &first));
    assert_ne!(Some(secret), shared(&three, &first));
    assert_ne!(Some(secret), shared(&three, &second));
    assert_ne!(secret, [0; 32]);
}

#[test]
fn an_empty_seed_and_a_weak_key_share_nothing() {
    let one = std::array::from_fn(|i| u8::from(i == 0));
    assert!(public(&[0; 32]).is_none());
    assert!(sign(&[0; 32], b"text").is_none());
    assert!(shared(&[0; 32], &public(&[1; 32]).unwrap_or_default()).is_none());
    for weak in [[0; 32], one, [255; 32], [2; 32]] {
        assert!(shared(&[1; 32], &weak).is_none(), "{weak:?}");
    }
}
