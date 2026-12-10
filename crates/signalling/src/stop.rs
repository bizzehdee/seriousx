//! The end of a session.
//!
//! The request is ported from `xbox-xcloud-player` (see `NOTICE`).

use crate::{
    client::{Request, SignallingClient},
    error::SignallingError,
    session::Session,
};

impl SignallingClient {
    /// Ends `session` on the streaming service.
    pub async fn stop_session(&self, session: Session) -> Result<(), SignallingError> {
        let request = Request::Delete {
            path: session.path(),
        };
        self.exchange(request, |reply| Ok(reply.require_success()?))
            .await?;

        tracing::info!("session stopped");
        Ok(())
    }
}
