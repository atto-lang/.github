# Backend work for actor placement

Use the same admission rules and private heap checks across all compilers. Report each profile independently. These are proposed implementation tasks.

| Backend | Tenant work | First evidence to collect |
| --- | --- | --- |
| Java | GraalVM Native Image isolates per tenant | Count isolates before and after spawning siblings. Exercise isolate shutdown with direct actors still running. See atto-source.java#3921. |
| .NET | WASM for untrusted tenants | Preserve trusted direct SHARED and ISOLATED paths. Verify denied imports and sibling bounds inside one tenant. Coordinate with atto-source.net#1251. |
| LLVM | Custom native domain | Separate process defense in depth in atto-source.llvm#2480 from the proposed in-process target. Verify generated accesses and trap containment before admission. |
| Cranelift | Custom native domain | Check lowered offsets, host calls and epoch checks on resumed turns. |
| Rust | Evaluate native domain reuse | Verify retirement with outstanding borrows and stale queued work. |
| Forge | Evaluate native domain reuse | Test sealed AOT calls with generation checks across optimized paths. |
| Wasmtime | Evaluate store and import boundaries | Preserve production denial. Measure limits and teardown in development with separate precompiler and runner. |
| JS | Evaluate host-specific enforcement | Test direct actor independence. Deny untrusted admission where enforceable quotas or termination are absent. |

## Native sharing decision

Prototype the same admission and retirement calls on LLVM and Cranelift first. Compare one common Rust implementation behind C handles with backend-local implementations on boundary overhead, failure containment and independent testing. Keep code generation checks local. Decide on a separate repository after both prototypes demonstrate equivalent semantics. No sandbox can be inferred from the choice of allocator.

For every row record commit, target, trust, placement, dispatch mode, guest thread profile, compiler invocation, actual guest trace and resource counters. Run direct controls alongside tenant shutdown. Record unsupported profiles explicitly.
