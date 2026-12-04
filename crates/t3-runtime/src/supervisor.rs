//! Explicit connection supervisor state machine (connect, backoff, probe, offline, blocked).
//!
//! Upstream references at `UPSTREAM`:
//! - `packages/client-runtime/src/connection/supervisor.ts`
//! - `docs/internals/09_connection-runtime.md`
//!
//! One owner drives transport retries:
//! - Transient failures use jittered, capped exponential backoff that resets only after a
//!   connection stays up for [`BACKOFF_RESET_AFTER_MS`].
//! - Auth/permission failures transition to [`State::Blocked`] and wait for an explicit retry.
//! - Network offline reports wait for an explicit wakeup or online transition; if already
//!   connected, wakeups and offline reports probe the live session rather than blindly dropping it.

/// Base retry delay (`RETRY_BASE_DELAY_MS` in `supervisor.ts`).
pub const RETRY_BASE_DELAY_MS: u64 = 1_000;

/// Maximum retry backoff ceiling (`RETRY_MAX_DELAY_MS` in `supervisor.ts`).
pub const RETRY_MAX_DELAY_MS: u64 = 300_000;

/// Fast retry after a previously established session drops (`SESSION_LOSS_RETRY_DELAY_MS`).
pub const SESSION_LOSS_RETRY_DELAY_MS: u64 = 250;

/// Minimum uptime before a dropped connection resets the backoff counter (`BACKOFF_RESET_AFTER_MS`).
pub const BACKOFF_RESET_AFTER_MS: i64 = 30_000;

/// Why a connection attempt failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FailureKind {
    /// Transient transport, timeout, or temporary server unavailability; eligible for backoff retry.
    Transient(String),
    /// Authentication, permission, or incompatible protocol; waits for an explicit retry.
    Blocked(String),
}

/// High-level phase exposed to the UI / runtime callers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ConnectionPhase {
    #[default]
    Available,
    Connecting,
    Connected,
    Reconnecting,
    Offline,
    Blocked,
}

/// Explicit state machine for one environment's connection lifecycle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// Disconnected and not trying to connect.
    Available { generation: u64 },
    /// Network is reported offline while disconnected; waits for online or explicit wakeup.
    Offline {
        generation: u64,
        attempt: u32,
        last_failure: Option<String>,
    },
    /// Opening a WebSocket and fetching initial `server.getConfig`.
    Connecting {
        generation: u64,
        attempt: u32,
        reconnecting: bool,
    },
    /// Live session established and serving subscriptions/RPCs.
    Connected {
        generation: u64,
        connected_at_ms: i64,
        probing: bool,
    },
    /// Waiting out a backoff timer before the next connect attempt.
    WaitingRetry {
        generation: u64,
        attempt: u32,
        delay_ms: u64,
        last_failure: String,
    },
    /// Stopped by an auth/protocol failure until the user explicitly retries.
    Blocked { generation: u64, reason: String },
}

impl Default for State {
    fn default() -> Self {
        Self::Available { generation: 0 }
    }
}

impl State {
    pub fn phase(&self) -> ConnectionPhase {
        match self {
            Self::Available { .. } => ConnectionPhase::Available,
            Self::Offline { .. } => ConnectionPhase::Offline,
            Self::Connecting {
                reconnecting: false,
                ..
            } => ConnectionPhase::Connecting,
            Self::Connecting {
                reconnecting: true, ..
            }
            | Self::WaitingRetry { .. } => ConnectionPhase::Reconnecting,
            Self::Connected { .. } => ConnectionPhase::Connected,
            Self::Blocked { .. } => ConnectionPhase::Blocked,
        }
    }

    pub fn generation(&self) -> u64 {
        match *self {
            Self::Available { generation }
            | Self::Offline { generation, .. }
            | Self::Connecting { generation, .. }
            | Self::Connected { generation, .. }
            | Self::WaitingRetry { generation, .. }
            | Self::Blocked { generation, .. } => generation,
        }
    }
}

/// Events fed into [`step`].
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    ConnectRequested,
    DisconnectRequested,
    RetryRequested,
    NetworkChanged {
        online: bool,
    },
    /// Foreground, focus, or explicit liveness wakeup.
    Wakeup,
    ConnectSucceeded {
        generation: u64,
        now_ms: i64,
    },
    ConnectFailed {
        generation: u64,
        error: FailureKind,
        jitter_unit: f64,
    },
    SessionDropped {
        generation: u64,
        reason: String,
        now_ms: i64,
        jitter_unit: f64,
    },
    ProbeSucceeded {
        generation: u64,
    },
    ProbeFailed {
        generation: u64,
        reason: String,
        now_ms: i64,
        jitter_unit: f64,
    },
    RetryTimerFired,
}

/// Side effects the runtime executes in response to a transition.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    StartConnect { generation: u64 },
    CloseSession { generation: u64 },
    StartProbe { generation: u64 },
    ScheduleRetry { delay_ms: u64 },
    CancelRetry,
}

/// Jittered, capped exponential backoff matching upstream `retryDelayMs` in `supervisor.ts`.
///
/// `jitter_unit` is in `[0.0, 1.0)`.
pub fn retry_delay_ms(failure_count: u32, jitter_unit: f64) -> u64 {
    let shift = failure_count.saturating_add(1).min(30);
    let exp = RETRY_BASE_DELAY_MS.saturating_mul(1u64 << shift);
    let ceiling = exp.min(RETRY_MAX_DELAY_MS) as f64;
    let half = ceiling / 2.0;
    let clamped = jitter_unit.clamp(0.0, 1.0);
    (half + half * clamped).round() as u64
}

/// Pure transition function for the connection supervisor.
pub fn step(state: &mut State, event: Event) -> Vec<Effect> {
    let mut effects = Vec::new();
    match (state.clone(), event) {
        (State::Available { generation }, Event::ConnectRequested | Event::RetryRequested) => {
            let next = generation + 1;
            *state = State::Connecting {
                generation: next,
                attempt: 0,
                reconnecting: false,
            };
            effects.push(Effect::StartConnect { generation: next });
        }

        (State::Offline { generation, .. }, Event::ConnectRequested | Event::RetryRequested | Event::Wakeup)
        | (State::Offline { generation, .. }, Event::NetworkChanged { online: true }) => {
            let next = generation + 1;
            *state = State::Connecting {
                generation: next,
                attempt: 0,
                reconnecting: true,
            };
            effects.push(Effect::StartConnect { generation: next });
        }

        (State::Blocked { generation, .. }, Event::RetryRequested | Event::ConnectRequested) => {
            let next = generation + 1;
            *state = State::Connecting {
                generation: next,
                attempt: 0,
                reconnecting: false,
            };
            effects.push(Effect::StartConnect { generation: next });
        }

        (
            State::WaitingRetry {
                generation,
                attempt,
                ..
            },
            Event::RetryTimerFired,
        ) => {
            let next = generation + 1;
            *state = State::Connecting {
                generation: next,
                attempt,
                reconnecting: true,
            };
            effects.push(Effect::StartConnect { generation: next });
        }

        (
            State::WaitingRetry { generation, .. },
            Event::RetryRequested | Event::Wakeup | Event::NetworkChanged { online: true },
        ) => {
            let next = generation + 1;
            effects.push(Effect::CancelRetry);
            *state = State::Connecting {
                generation: next,
                attempt: 0,
                reconnecting: true,
            };
            effects.push(Effect::StartConnect { generation: next });
        }

        (
            State::WaitingRetry {
                generation,
                attempt,
                last_failure,
                ..
            },
            Event::NetworkChanged { online: false },
        ) => {
            effects.push(Effect::CancelRetry);
            *state = State::Offline {
                generation,
                attempt,
                last_failure: Some(last_failure),
            };
        }

        (
            State::Connecting { generation, .. },
            Event::ConnectSucceeded {
                generation: ev_gen,
                now_ms,
            },
        ) if ev_gen == generation => {
            *state = State::Connected {
                generation,
                connected_at_ms: now_ms,
                probing: false,
            };
        }

        (
            State::Connecting {
                generation,
                attempt,
                ..
            },
            Event::ConnectFailed {
                generation: ev_gen,
                error,
                jitter_unit,
            },
        ) if ev_gen == generation => match error {
            FailureKind::Blocked(reason) => {
                *state = State::Blocked { generation, reason };
            }
            FailureKind::Transient(reason) => {
                let delay_ms = retry_delay_ms(attempt, jitter_unit);
                *state = State::WaitingRetry {
                    generation,
                    attempt: attempt.saturating_add(1),
                    delay_ms,
                    last_failure: reason,
                };
                effects.push(Effect::ScheduleRetry { delay_ms });
            }
        },

        // Connected: wakeups, explicit retries, and even offline reports probe first instead of
        // blindly dropping a working socket (docs/internals/09_connection-runtime.md).
        (
            State::Connected {
                generation,
                connected_at_ms,
                probing: false,
            },
            Event::Wakeup | Event::RetryRequested | Event::NetworkChanged { .. },
        ) => {
            *state = State::Connected {
                generation,
                connected_at_ms,
                probing: true,
            };
            effects.push(Effect::StartProbe { generation });
        }

        (
            State::Connected {
                generation,
                connected_at_ms,
                probing: true,
            },
            Event::ProbeSucceeded { generation: ev_gen },
        ) if ev_gen == generation => {
            *state = State::Connected {
                generation,
                connected_at_ms,
                probing: false,
            };
        }

        (
            State::Connected {
                generation,
                connected_at_ms,
                ..
            },
            Event::SessionDropped {
                generation: ev_gen,
                reason,
                now_ms,
                jitter_unit,
            }
            | Event::ProbeFailed {
                generation: ev_gen,
                reason,
                now_ms,
                jitter_unit,
            },
        ) if ev_gen == generation => {
            effects.push(Effect::CloseSession { generation });
            let stable = now_ms.saturating_sub(connected_at_ms) >= BACKOFF_RESET_AFTER_MS;
            let (next_attempt, delay_ms) = if stable {
                (0, SESSION_LOSS_RETRY_DELAY_MS)
            } else {
                (1, retry_delay_ms(0, jitter_unit))
            };
            *state = State::WaitingRetry {
                generation,
                attempt: next_attempt,
                delay_ms,
                last_failure: reason,
            };
            effects.push(Effect::ScheduleRetry { delay_ms });
        }

        (cur, Event::DisconnectRequested) => {
            let generation = cur.generation();
            match cur {
                State::Connected { .. } | State::Connecting { .. } => {
                    effects.push(Effect::CloseSession { generation });
                }
                State::WaitingRetry { .. } => {
                    effects.push(Effect::CancelRetry);
                }
                State::Available { .. } | State::Offline { .. } | State::Blocked { .. } => {}
            }
            *state = State::Available { generation };
        }

        // Ignore stale generation events or no-op signals.
        _ => {}
    }
    effects
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_and_caps_at_300s() {
        // jitter_unit = 0.0 gives exact half-ceiling; 1.0 gives full ceiling.
        assert_eq!(retry_delay_ms(0, 0.0), 1_000);
        assert_eq!(retry_delay_ms(0, 1.0), 2_000);
        assert_eq!(retry_delay_ms(1, 0.0), 2_000);
        assert_eq!(retry_delay_ms(1, 1.0), 4_000);
        assert_eq!(retry_delay_ms(20, 1.0), RETRY_MAX_DELAY_MS);
        assert_eq!(retry_delay_ms(20, 0.0), RETRY_MAX_DELAY_MS / 2);
    }

    #[test]
    fn connect_retry_probe_and_stable_reset_flow() {
        let mut s = State::default();
        assert_eq!(s.phase(), ConnectionPhase::Available);

        assert_eq!(
            step(&mut s, Event::ConnectRequested),
            vec![Effect::StartConnect { generation: 1 }]
        );
        assert_eq!(s.phase(), ConnectionPhase::Connecting);

        // Transient failure schedules backoff retry.
        assert_eq!(
            step(
                &mut s,
                Event::ConnectFailed {
                    generation: 1,
                    error: FailureKind::Transient("refused".into()),
                    jitter_unit: 0.0,
                }
            ),
            vec![Effect::ScheduleRetry { delay_ms: 1_000 }]
        );
        assert_eq!(s.phase(), ConnectionPhase::Reconnecting);

        // Retry timer fires -> generation 2.
        assert_eq!(
            step(&mut s, Event::RetryTimerFired),
            vec![Effect::StartConnect { generation: 2 }]
        );
        assert_eq!(
            step(
                &mut s,
                Event::ConnectSucceeded {
                    generation: 2,
                    now_ms: 10_000,
                }
            ),
            vec![]
        );
        assert_eq!(s.phase(), ConnectionPhase::Connected);

        // Wakeup while connected probes rather than reconnecting.
        assert_eq!(
            step(&mut s, Event::Wakeup),
            vec![Effect::StartProbe { generation: 2 }]
        );
        assert_eq!(step(&mut s, Event::ProbeSucceeded { generation: 2 }), vec![]);

        // Dropping after >= 30s uptime uses the fast 250ms session-loss retry.
        assert_eq!(
            step(
                &mut s,
                Event::SessionDropped {
                    generation: 2,
                    reason: "eof".into(),
                    now_ms: 45_000,
                    jitter_unit: 0.5,
                }
            ),
            vec![
                Effect::CloseSession { generation: 2 },
                Effect::ScheduleRetry {
                    delay_ms: SESSION_LOSS_RETRY_DELAY_MS,
                },
            ]
        );
    }

    #[test]
    fn auth_failure_blocks_until_explicit_retry() {
        let mut s = State::default();
        step(&mut s, Event::ConnectRequested);
        assert_eq!(
            step(
                &mut s,
                Event::ConnectFailed {
                    generation: 1,
                    error: FailureKind::Blocked("unauthorized".into()),
                    jitter_unit: 0.0,
                }
            ),
            vec![]
        );
        assert_eq!(s.phase(), ConnectionPhase::Blocked);
        // Passive wakeup doesn't loop blocked auth failures.
        assert_eq!(step(&mut s, Event::Wakeup), vec![]);
        // Explicit retry starts a new attempt.
        assert_eq!(
            step(&mut s, Event::RetryRequested),
            vec![Effect::StartConnect { generation: 2 }]
        );
    }
}
