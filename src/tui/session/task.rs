//! The work of a background task with its panic caught. A feature sets a flag before its task
//! starts, and only its `Msg` clears the flag. Thus a task must send its `Msg` also when its work
//! panics: the work runs as a task of its own, and a panic becomes an error.

use std::fmt::Display;

use tokio::task::JoinError;

/// Runs the async `work` as a task of its own, so a panic gives an error and not a lost
/// message. The error is the text of the error chain.
pub(crate) async fn caught<T, E>(
    work: impl Future<Output = Result<T, E>> + Send + 'static,
) -> Result<T, String>
where
    T: Send + 'static,
    E: Display + Send + 'static,
{
    joined(tokio::spawn(work).await)
}

/// Runs the synchronous `work` on a thread of the blocking pool, so it does not hold an async
/// worker. A panic gives an error.
pub(crate) async fn blocking<T, E>(
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, String>
where
    T: Send + 'static,
    E: Display + Send + 'static,
{
    joined(tokio::task::spawn_blocking(work).await)
}

/// The result of a joined task as the text of its error chain, or the text of its panic.
fn joined<T, E: Display>(joined: Result<Result<T, E>, JoinError>) -> Result<T, String> {
    match joined {
        Ok(result) => result.map_err(|error| format!("{error:#}")),
        Err(error) => Err(failed(&error)),
    }
}

/// The error text of a task that panicked or that the runtime cancelled.
fn failed(error: &JoinError) -> String {
    format!("the task failed: {error}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn a_panic_of_the_work_gives_an_error() {
        let error = caught(async { Ok::<_, String>("x".parse::<u8>().unwrap()) })
            .await
            .unwrap_err();
        assert!(error.starts_with("the task failed: "), "{error}");
        let error = blocking(|| Ok::<_, String>("x".parse::<u8>().unwrap()))
            .await
            .unwrap_err();
        assert!(error.contains("panicked"), "{error}");
    }

    #[tokio::test]
    async fn an_error_of_the_work_keeps_its_chain() {
        let work = async { Err::<(), _>(anyhow::anyhow!("no tile").context("draw the map")) };
        assert_eq!(caught(work).await, Err("draw the map: no tile".to_owned()));
        assert_eq!(blocking(|| Ok::<_, String>(3)).await, Ok(3));
    }
}
