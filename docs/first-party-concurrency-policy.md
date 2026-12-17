# First-party concurrency policy

Proposed organization-wide contributor policy. Canonical proposal: https://github.com/atto-lang/atto-spec/pull/922.

All Tier-1 standard profiles must provide await, stackless continuations, actors, tasks, futures, scheduling, timers, asynchronous I/O, cancellation, structured concurrency, channels, streams, backpressure and supervision without requiring Atto users to install a Tokio-equivalent library or initialize an executor. Backend dependencies may be internal but must not leak into public Atto APIs. Hungry actors retain exclusive execution affinity and stackless semantics. Strict single-thread profiles must not silently weaken affinity guarantees. Preserve actual spec syntax, AOT and applicable zero-GC guarantees.

Review gate: require compiled Atto-only async application evidence, no external application runtime setup, single/multi-worker and hungry actor qualification where supported, stack-safe dispatch and deterministic cleanup. Record exact head/tree and executed steps; zero-step CI is NOT_EXECUTED. Optional extensions are permitted, but cannot substitute for the standard runtime. This policy is proposed, not evidence of implementation.
