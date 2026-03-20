/// Error type for the bidsl library.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Parse(#[from] crate::parse::ParseError),

    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
