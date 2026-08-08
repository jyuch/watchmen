use thiserror::Error;

#[derive(Error, Debug)]
pub enum ExecutionError {
    #[error("Deadline already exceeded")]
    DeadlineAlreadyExceeded,
}
