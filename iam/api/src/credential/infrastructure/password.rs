use crate::credential::domain::error::CredentialError;
use argon2::{
    Argon2, PasswordHash, PasswordHasher, PasswordVerifier,
    password_hash::{Error as HashError, SaltString, rand_core::OsRng},
};
use secrecy::{ExposeSecret, SecretString};

pub(crate) async fn hash_password(secret: SecretString) -> Result<String, CredentialError> {
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::generate(&mut OsRng);
        Argon2::default()
            .hash_password(secret.expose_secret().as_bytes(), &salt)
            .map(|hash| hash.to_string())
            .map_err(|_| {
                crate::error::internal("credential.crypto");
                CredentialError::Internal
            })
    })
    .await
    .map_err(|_| {
        crate::error::internal("credential.crypto");
        CredentialError::Internal
    })?
}

pub(crate) async fn verify_password(
    credential_hash: String,
    secret: SecretString,
) -> Result<bool, CredentialError> {
    tokio::task::spawn_blocking(move || {
        if !credential_hash.starts_with("$argon2id$") {
            return Err(CredentialError::Internal);
        }
        let parsed = PasswordHash::new(&credential_hash).map_err(|_| {
            crate::error::internal("credential.crypto");
            CredentialError::Internal
        })?;
        match Argon2::default().verify_password(secret.expose_secret().as_bytes(), &parsed) {
            Ok(()) => Ok(true),
            Err(HashError::Password) => Ok(false),
            Err(_) => Err(CredentialError::Internal),
        }
    })
    .await
    .map_err(|_| {
        crate::error::internal("credential.crypto");
        CredentialError::Internal
    })?
}
