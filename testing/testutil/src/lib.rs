//! General-purpose testing support.

use std::env::VarError;

use anyhow::{Context, Result, bail};

/// The environment variable a seed is replayed from.
const TEST_SEED_ENV_VAR: &str = "VARCH_TEST_SEED";

/// The random seed a test draws its values from, printed as it runs.
///
/// Drawn afresh by default, so runs explore new values over time, and read
/// from `VARCH_TEST_SEED` to replay one that failed.
pub fn seed() -> Result<u64> {
    let seed = match std::env::var(TEST_SEED_ENV_VAR) {
        Ok(value) => value
            .parse()
            .with_context(|| format!("{TEST_SEED_ENV_VAR} is not a seed: {value:?}"))?,
        Err(VarError::NotPresent) => rand::random(),
        Err(err) => bail!("{TEST_SEED_ENV_VAR} is not a seed: {err}"),
    };
    println!("seed: {seed} (replay with {TEST_SEED_ENV_VAR}={seed})");
    Ok(seed)
}
