//! Work the runtime sends on a connected session besides its subscriptions: commands, one at a
//! time, and the sidebar's message search.
//!
//! Upstream: `packages/client-runtime/src/state/threadCommands.ts` runs thread commands through
//! one scheduler with `concurrency: { mode: "serial" }`, so a drop's unpin lands before its
//! reorder; `apps/web/src/state/queries.ts` (`useThreadSearch`) debounces the search 120 ms and
//! cuts the query to `THREAD_SEARCH_QUERY_MAX_LENGTH`.

use futures_channel::mpsc;
use futures_util::StreamExt;
use t3_kernel::{ThreadId, ThreadSearchResults, searches_messages};
use t3_wire::types::{OrchestrationV2Command, OrchestrationV2SearchThreadsInput};
use t3_wire::{RpcSession, rpc};

use crate::platform::spawn_task;

/// `THREAD_SEARCH_DEBOUNCE_MS`.
pub(crate) const SEARCH_DEBOUNCE_MS: i64 = 120;
/// `THREAD_SEARCH_QUERY_MAX_LENGTH`.
const SEARCH_QUERY_MAX_CHARS: usize = 200;

/// Sends commands on a session in order, each after the previous one's reply.
pub(crate) struct CommandQueue {
    tx: mpsc::UnboundedSender<OrchestrationV2Command>,
}

impl CommandQueue {
    /// Starts the queue's task; it ends when the queue is dropped.
    pub(crate) fn start(session: RpcSession) -> Self {
        let (tx, mut rx) = mpsc::unbounded::<OrchestrationV2Command>();
        spawn_task(async move {
            while let Some(command) = rx.next().await {
                // A failed command doesn't hold up the next; the shell update tells the truth.
                let _ = session
                    .call::<rpc::OrchestrationDispatchCommand>(&command)
                    .await;
            }
        });
        Self { tx }
    }

    pub(crate) fn push(&self, command: OrchestrationV2Command) {
        let _ = self.tx.unbounded_send(command);
    }
}

/// The query as `useThreadSearch` sends it: trimmed, cut to 200 characters, trimmed again.
pub(crate) fn normalize_search_query(query: &str) -> String {
    query
        .trim()
        .chars()
        .take(SEARCH_QUERY_MAX_CHARS)
        .collect::<String>()
        .trim()
        .to_owned()
}

/// A search waiting out its debounce.
#[derive(Debug, Default)]
pub(crate) struct PendingSearch {
    pub query: String,
    pub due_ms: i64,
}

/// Runs `query` on the server (when it has a word long enough to search messages) and hands
/// back its matches; a query that can't search messages answers empty at once.
pub(crate) fn run_search(
    session: Option<&RpcSession>,
    query: String,
    done: impl FnOnce(ThreadSearchResults) + Send + 'static,
) {
    let session = match session {
        Some(session) if searches_messages(&query) => session.clone(),
        _ => {
            done(ThreadSearchResults {
                query,
                threads: Vec::new(),
            });
            return;
        }
    };
    let Ok(input) = serde_json::from_value::<OrchestrationV2SearchThreadsInput>(
        serde_json::json!({ "query": query }),
    ) else {
        return;
    };
    spawn_task(async move {
        let threads = match session
            .call::<rpc::OrchestrationSearchThreads>(&input)
            .await
        {
            Ok(result) => {
                let mut ids: Vec<ThreadId> = Vec::new();
                for m in result.matches {
                    let id = ThreadId(m.thread_id);
                    if !ids.contains(&id) {
                        ids.push(id);
                    }
                }
                ids
            }
            // Upstream shows no message matches for a failed search.
            Err(_) => Vec::new(),
        };
        done(ThreadSearchResults { query, threads });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_the_query_as_use_thread_search() {
        assert_eq!(normalize_search_query("  fix sidebar  "), "fix sidebar");
        let long = format!("{} x", "a".repeat(199));
        assert_eq!(normalize_search_query(&long), "a".repeat(199));
    }

    #[test]
    fn a_short_query_answers_empty_without_a_session() {
        let (tx, rx) = std::sync::mpsc::channel();
        run_search(None, "ab".into(), move |r| tx.send(r).expect("send"));
        assert_eq!(
            rx.recv().expect("answer"),
            ThreadSearchResults {
                query: "ab".into(),
                threads: vec![],
            }
        );
    }
}
