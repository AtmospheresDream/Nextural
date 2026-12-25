#[cfg(not(target_family = "wasm"))]
mod ffi;
#[cfg(test)]
mod tests;

use ed25519_compact::{KeyPair, PublicKey, Seed, Signature, x25519};

const MESSAGE_MAX: usize = 256;

fn signed(message: &[u8], signature: &[u8; 64], keys: &[[u8; 32]]) -> bool {
    let signature = Signature::new(*signature);
    keys.iter()
        .any(|key| PublicKey::new(*key).verify(message, &signature).is_ok())
}

fn pair(seed: &[u8; 32]) -> Option<KeyPair> {
    KeyPair::try_from_seed(Seed::new(*seed)).ok()
}

fn public(seed: &[u8; 32]) -> Option<[u8; 32]> {
    Some(*pair(seed)?.pk)
}

fn sign(seed: &[u8; 32], message: &[u8]) -> Option<[u8; 64]> {
    Some(*pair(seed)?.sk.sign(message, None))
}

fn shared(seed: &[u8; 32], other: &[u8; 32]) -> Option<[u8; 32]> {
    let mine = x25519::SecretKey::from_ed25519(&pair(seed)?.sk).ok()?;
    let other = x25519::PublicKey::from_ed25519(&PublicKey::new(*other)).ok()?;
    Some(*other.dh(&mine).ok()?)
}
