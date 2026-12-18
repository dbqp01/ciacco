//! Profile-local Internet permission shared by desktop, CLI, and integrations.

use std::{future::Future, sync::Arc};

use tokio::sync::watch;

use crate::contracts::{CoreError, CoreResult};

#[derive(Clone, Copy, Debug)]
struct State {
    enabled: bool,
    revision: u64,
}

#[derive(Clone, Debug)]
pub struct InternetAccess {
    state: Arc<watch::Sender<State>>,
}

#[derive(Clone, Debug)]
pub struct InternetLease {
    access: InternetAccess,
    revision: u64,
}

pub(crate) async fn run_optional<T>(
    lease: Option<InternetLease>,
    future: impl Future<Output = CoreResult<T>>,
) -> CoreResult<T> {
    match lease {
        Some(lease) => lease.run(future).await?,
        None => future.await,
    }
}

impl InternetAccess {
    pub(crate) fn new(enabled: bool) -> Self {
        Self {
            state: Arc::new(watch::Sender::new(State {
                enabled,
                revision: 0,
            })),
        }
    }

    pub fn enabled(&self) -> bool {
        self.state.borrow().enabled
    }

    pub(crate) fn set_enabled(&self, enabled: bool) {
        self.state.send_if_modified(|state| {
            if state.enabled == enabled {
                return false;
            }
            *state = State {
                enabled,
                revision: state.revision.wrapping_add(1),
            };
            true
        });
    }

    pub fn lease(&self) -> CoreResult<InternetLease> {
        let state = *self.state.borrow();
        if !state.enabled {
            return Err(disabled());
        }
        Ok(InternetLease {
            access: self.clone(),
            revision: state.revision,
        })
    }
}

impl InternetLease {
    pub fn check(&self) -> CoreResult<()> {
        let state = self.access.state.borrow();
        if state.enabled && state.revision == self.revision {
            Ok(())
        } else {
            Err(disabled())
        }
    }

    /// Drop the pending future on revocation, even if Internet is turned on
    /// again before the next poll. A previous request must not silently resume.
    pub async fn run<T>(&self, future: impl Future<Output = T>) -> CoreResult<T> {
        let mut changes = self.access.state.subscribe();
        self.check()?;
        tokio::select! {
            biased;
            _ = changes.changed() => Err(disabled()),
            output = future => { self.check()?; Ok(output) }
        }
    }
}

fn disabled() -> CoreError {
    CoreError::Conflict(
        "Internet desactivado en Ciacco. La biblioteca local sigue disponible.".into(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn switching_off_cancels_inflight_and_reenable_requires_a_fresh_lease() {
        let access = InternetAccess::new(true);
        let old = access.lease().unwrap();
        let waited = old.clone();
        let (started, waiting) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move {
            waited
                .run(async {
                    started.send(()).unwrap();
                    std::future::pending::<()>().await
                })
                .await
        });
        waiting.await.unwrap();
        access.set_enabled(false);
        assert!(access.lease().is_err());
        access.set_enabled(true);
        assert!(
            tokio::time::timeout(std::time::Duration::from_secs(1), task)
                .await
                .unwrap()
                .unwrap()
                .is_err()
        );
        assert!(old.check().is_err());
        assert_eq!(access.lease().unwrap().run(async { 42 }).await.unwrap(), 42);
    }
}
