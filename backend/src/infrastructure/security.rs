use argon2::{
    Argon2,
    password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString, rand_core::OsRng},
};
use rand::{RngCore, rngs::OsRng as RandomOsRng};

use crate::application::{
    api_clients::ApiSecretGenerator,
    auth::{PasswordService, SessionTokenGenerator},
};

pub struct Argon2PasswordService;

impl PasswordService for Argon2PasswordService {
    fn hash(&self, password: &str) -> anyhow::Result<String> {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(password.as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|error| anyhow::anyhow!("Could not hash password: {error}"))
    }

    fn verify(&self, password: &str, encoded_hash: &str) -> bool {
        PasswordHash::new(encoded_hash).ok().is_some_and(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
    }
}

pub struct RandomSessionTokenGenerator;

impl SessionTokenGenerator for RandomSessionTokenGenerator {
    fn generate(&self) -> String {
        let mut bytes = [0_u8; 32];
        RandomOsRng.fill_bytes(&mut bytes);
        hex::encode(bytes)
    }
}

impl ApiSecretGenerator for RandomSessionTokenGenerator {
    fn generate(&self) -> String {
        let mut bytes = [0_u8; 32];
        RandomOsRng.fill_bytes(&mut bytes);
        hex::encode(bytes)
    }
}
