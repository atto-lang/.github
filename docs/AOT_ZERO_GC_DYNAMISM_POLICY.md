# AttoLang organization policy: AOT and controlled dynamism

Every supported Atto deployment requires **full guest AOT**, including development, tests and debugging. OresVM hosts compiled code and owns scheduling, isolation and lifecycle. It must never interpret Atto source, AST, IR or bytecode. Every reachable path must work with JIT disabled. Reject unsupported programs before executable output.

Only optional optimization of existing AOT code and authorized instrumentation of side effects (such as logging and tracing) may use JIT. Never use it for initial compilation, missing targets or recovery. Sealed builds disable JIT entirely. Preserve application effects and cleanup when probes are disabled, refused or removed. Qualify zero guest tracing GC and process zero GC independently.


**Architectural review directive, not a declaration of compiler support.** Use [atto-spec](https://github.com/atto-lang/atto-spec) for current language semantics, [atto-target-profiles](https://github.com/atto-lang/atto-target-profiles) for target restrictions, [atto-platform-conformance](https://github.com/atto-lang/atto-platform-conformance) for executed proof, and the [backend capability matrix](https://github.com/atto-lang/.github/blob/main/docs/compiler-feature-matrix.md) for design responsibilities. The old Oreslang-language and organization PRs are migration context, not current normative authority.

**Dependency linkage and call dispatch are independent.** Static linkage includes a dependency in the image. Dynamic linkage binds an authenticated, ABI-compatible precompiled module before its initializers run. Either can use a fixed call target or select among admitted compiled targets at runtime. For example, a shared library can export one fixed function, and a static executable can use a vtable. Mixed linkage chooses per dependency. Sealed builds require static guest linkage but still permit closed dynamic dispatch. Neither choice authorizes runtime compilation or live rebinding. Only actors may upgrade under the separate generation protocol. See [package linkage](https://github.com/atto-lang/atto-spec/blob/main/language/package-linkage-profiles-v1.md).

## Mandatory author/reviewer checklist

1. Require a JIT-disabled guest run for **sealed full guest AOT**, or separately governed precompiled-module AOT. Sealed AOT must execute only precompiled, verified and authenticated guest code: forbid guest eval, runtime source compilation, arbitrary class/method injection, unbounded reflection, monkey-patching, unknown proxy types, and silent interpreter/JIT fallback. Hot-loaded precompiled modules may be admitted by an authenticated, capability-checked manifest and safe ABI/lifecycle rules; do not conflate these with runtime guest compilation. Fail before executable IR when unsupported.
2. Preserve expressive features via compiler-known finite metadata: virtual methods, interfaces, typeclasses, generics, hygienic macros, statically lowered closures/async continuations, and generated proxy forwarders for a known class/interface. Static class-level methods are not magically instance methods; no privacy/effect/capability escalation.
3. Name the memory claim: managed-host, **zero guest tracing-GC**, or independently demonstrated **process zero-GC**. Java/.NET/JavaScript hosts may remain GC-managed despite AOT/trampolines/off-heap actor arenas. Wasm guest linear memory does not remove browser JS GC.
4. Check current Atto ownership operations (`borrow!`/`take!`/`share!`/`copy!`/`copy!!`/`pin!`/`drop!`, with implicit shared borrowing where valid), actor heaps, continuations, closure captures, reference cycles, long-lived actor reclamation, bounded quotas/OOM, cancellation and generation-fenced exactly-once cleanup. Channels/pub-sub carry Sendable data, never arbitrary functions/closures/foreign pointers.
5. Preserve **current** approved Atto language semantics, including contextual `^` return forms and supported bitwise operators; do not revive historical blanket exclusions for `%`, `^`, `^^` or other tokens. Distinguish equality from identity, function pipelines from actor pipelines, and explicit Option/Result/Future effects. Unsupported frontend syntax must fail closed; use canonical `.atto` for new guest code.
6. Provide positive and **negative-before-IR** compiler tests for dynamic feature boundaries (eval, unknown proxy, reflection escalation, borrow escape across await, closure transport, cycles, hidden fallback), plus real runtime cancellation/allocator stress. For AOT/zero-GC claims, capture exact source/compiler/fixture SHAs, generated artifact hash and actual stepful guest execution and GC instrumentation. `steps=[]` or `steps=null` is NOT_EXECUTED.

## AOT/JIT instrumentation, tenant security and fault containment

JIT optimization and AOT binaries must preserve shared language semantics and a typed instrumentation/event ABI. Sealed guest AOT may use pre-emitted probes, protected safe points and runtime enable masks; this is not permission for arbitrary executable patching or host-object introspection. Graal Native Image and .NET NativeAOT are **host AOT**, not automatic guest AOT; host-managed GC may remain.

For mutually untrusted tenants in one OS process, require an independently verified memory/control-flow safety boundary. Separate actor heaps, stacks, host Workers and POSIX signal handlers alone are insufficient to promise survival of native SIGSEGV or stack overflow. If the native model is not proven, require a stronger process-isolated fallback.

For the strict untrusted guest profile, forbid direct filesystem/environment/subprocess/FFI/raw descriptors and uncontrolled OS I/O; allow only brokered network I/O through revocable, generation-fenced tenant-bound socket capabilities and separately authorized connect/bind/accept/read/write rights. Deno-style flag parsing, including flags-2-env where applicable, is not itself the enforcement boundary.

This document does not grant permission to mirror private source or bypass reviews, required checks, existing Rust-only tooling, sandbox capabilities or deployment approvals. Brand and repository migration do not establish backend parity.

## Minimum review and test matrix

| Positive evidence | Mandatory negative or stress counterpart |
| --- | --- |
| Static virtual dispatch and compiler-generated `Proxy<T>` wrapper | unknown target, reflection escalation, missing dispatch edge, private/static confusion |
| AOT-linked macros/generics/reflection descriptors | runtime `eval`, code injection, open-ended class creation, hidden interpreter fallback |
| Ownership-safe closures, moved task frames | escaping loan across `await`, closure/function sent across actor boundary, double-drop/use-after-take |
| Actor local heap and long-lived operation churn | allocation failure, quotas, strong-cycle misuse, actor cancellation and restart with pending I/O |
| Precompiled hot-upgrade in explicitly governed mode | unsigned/unapproved ABI, stale generation, retired frame/handle access |
| Verified guest binary/module and allocator behavior | host-only mock, parser-only acceptance, source-free canary, `steps=[]` or `steps=null` |

**Classify test oracles by enforcement stage.** Forbidden source constructs and statically provable ownership violations must produce the intended compile-time diagnostic before executable IR. Missing dispatch/cleanup edges and accidental interpreter/JIT dependencies require lowering/artifact evidence, not fabricated source errors. Stale generations, cancellation/restart races and allocation failures require actual guest runtime negative/stress execution. A zero-step runner job never satisfies any of these gates.

**No promotion from TARGET to IMPLEMENTED/PARITY without real backend-specific compiler-backed guest execution and independent review.** Record separate findings for Java/GraalVM, LLVM, .NET, Wasm, Forge/Cranelift, JavaScript, Rust and HDL profiles; do not present experimental scalar code as full language support.

## Governance preserved

Do not bypass required reviewers, branch protection or CI; zero-step runner admission is NOT_EXECUTED. Do not transfer private source trees to unapproved organizations. Do not add Python: first-party tooling remains Rust-only under [the existing policy](RUST_ONLY_POLICY.md). This guidance is additive and does not loosen the existing ownership, actor, capability or security contracts.
