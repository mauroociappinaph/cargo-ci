# SDD Proposal: Rust CI/CD Task Executor

**Change ID**: `rust-ci-cd-task-executor`
**Status**: `proposal`
**Created**: 2026-06-16
**Author**: SDD Proposal Executor

---

## 1. Problem Statement

### 1.1 Core Pain Points

Rust teams managing polyglot monorepos face a **CI/CD boilerplate crisis**:

| Pain Point | Quantified Impact |
|------------|-------------------|
| **YAML boilerplate** | 419 practitioners surveyed (ACM 2024): workflow maintenance = top burden; 50+ repos × 15+ workflow files = 750+ files to maintain |
| **Local debugging impossible** | "15-min pipeline for 3-line fix" (depot.dev); push-to-see-results cycle wastes 30-60 min/day per developer |
| **No affected computation for Rust** | Nx/Turborepo solve this for JS/TS/Go; Cargo workspaces have **zero equivalent** — full test suite runs on every change |
| **Dependency management complexity** | Manual `needs: [build, lint, test]` repeated across jobs; "Standard path filters fail when dependency graph gets complex" (Monorepo CI/CD 2026) |
| **Agent-unfriendly execution** | AI agents waste tokens waiting for full pipeline re-run; no single-job re-run; no structured causality evidence |

### 1.2 Why Existing Solutions Fall Short

| Tool | Gap |
|------|-----|
| **rustyochestrator** | YAML-based, no compile-time validation, no affected computation |
| **dagger** | Requires container runtime, steep learning curve, not single-binary |
| **sykli** | Early stage, BEAM runtime dependency, limited Rust ecosystem integration |
| **dagx** | Library-only, no CLI, no CI integration, no caching/affected |
| **tasked** | v0.0.3, embeddable only, no DSL, no affected analysis |
| **gh-workflow** | Generates YAML only, no local execution, no caching |
| **Nx/Turborepo** | JS/TS/Go ecosystems only; Cargo workspace support absent |

**The market gap**: No solution combines **compile-time DAG safety** + **local-first single-binary execution** + **Rust-native affected computation** + **agent-friendly structured evidence** + **boilerplate elimination via inference**.

---

## 2. Proposed Solution

**`cargo-ci`** — A Rust-based CI/CD pipeline task executor that eliminates boilerplate through **inference**, **smart defaults**, and a **composable Rust DSL**, with compile-time dependency validation and local-first execution.

### 2.1 Core Philosophy

> **Define pipelines in Rust, not YAML. Infer dependencies from code, not manual configuration. Execute locally identically to CI. Produce evidence agents can reason about.**

### 2.2 Target Users

| Primary | Secondary |
|---------|-----------|
| Rust team leads managing 20+ crate workspaces | Polyglot monorepo teams (Rust + JS/TS + Go) |
| Platform engineers building internal CI platforms | Agentic engineering teams (AI-assisted development) |
| Open-source maintainers with complex Cargo workspaces | Teams migrating from GitHub Actions/GitLab CI |

### 2.3 Core Value Propositions (Differentiated)

1. **Compile-Time DAG Safety** — Cycles caught at `cargo build`, not CI runtime (via dagx-style type-state)
2. **Zero-Boilerplate Inference** — Tasks auto-discovered from `Cargo.toml` + project structure; `needs` inferred from crate dependencies
3. **Local-First Single Binary** — `cargo install cargo-ci` → 15MB static binary; identical behavior locally and in CI; zero external deps
4. **Rust-Native Affected Computation** — `cargo metadata` + git diff → transitive closure of affected crates; 5-10x CI time reduction typical
4. **Agent-Native Evidence** — Structured JSONL output with causality, timings, cache predictions, error contexts for AI consumption

---

## 3. Key Features

### 3.1 Pipeline Definition (Rust DSL)

```rust
// ci/pipeline.rs — ~25 lines for 5-task pipeline
use cargo_ci::{pipeline, task, Pipeline};

#[pipeline]
struct MyPipeline {
    #[task(needs = ["build"])]
    test: TestTask,
    
    #[task(needs = ["test"])]
    clippy: ClippyTask,
    
    #[task(needs = ["test"])]
    docs: DocsTask,
    
    #[task(needs = ["clippy", "docs"])]
    release: ReleaseTask,
}

// Auto-inferred from Cargo.toml deps:
// build -> test -> {clippy, docs} -> release
```

**Boilerplate elimination mechanisms:**
- **Conventional tasks**: `cargo test`, `cargo build`, `cargo clippy`, `cargo doc` auto-registered per crate
- **Dependency inference**: `Cargo.toml` `dependencies` → implicit `needs` edges
- **Global defaults**: Single `PipelineConfig` for cache, env, secrets, retry policies
- **Composable fragments**: `mod ci_fragments;` — reusable pipeline pieces as Rust modules

### 3.2 Compile-Time Dependency Validation

- **dagx-inspired type-state**: `Pipeline<Validated>` vs `Pipeline<Unvalidated>`
- **Cycle detection at compile time** via proc macro expansion
- **Unused task warnings** — dead code detection for pipeline tasks
- **IDE support**: rust-analyzer shows DAG graph, jump-to-definition for tasks

### 3.3 Execution Modes

| Mode | Storage | Use Case |
|------|---------|----------|
| **Ephemeral** | In-memory | Local dev, CI (fast, no persistence) |
| **Durable** | SQLite (embedded) | Long-running, crash recovery, agent pause/resume |
| **Distributed** | (v1.0) | Multi-machine execution via work-stealing |

### 3.4 Caching Strategy

- **Content-addressable**: Blake3 hash of `(task_def + inputs + env + Cargo.lock)`
- **Local cache**: `~/.cache/cargo-ci/` (configurable)
- **Remote cache**: S3-compatible protocol (optional, v0.5)
- **Auto-invalidation**: Input hash change → cache miss; no manual key construction

### 3.5 Affected Computation (Rust-Native)

```
cargo metadata  →  Project graph (crates + deps)
       ↓
git diff HEAD~1  →  Changed files
       ↓
Transitive closure  →  Affected crates + tasks
       ↓
Minimal DAG  →  Execute only what's necessary
```

### 3.6 Artifact Model

| Scope | Mechanism |
|-------|-----------|
| **Intra-pipeline** | Implicit — task outputs auto-passed to dependent tasks |
| **Cross-pipeline** | Explicit — `artifact::export()` / `artifact::import()` |
| **Retention** | Configurable TTL + content-addressable deduplication |

### 3.7 Agent-Friendly Evidence Format (JSONL)

```json
{"event":"task_start","task":"test","crate":"core","timestamp":"...","cache_key":"abc123","predicted_hit":true}
{"event":"task_complete","task":"test","status":"success","duration_ms":1240,"outputs":["target/debug/deps/libcore-*.rlib"],"causality":["build"]}
{"event":"pipeline_complete","status":"success","total_ms":4500,"affected_crates":["core","api"],"skipped_crates":["cli","docs"]}
```

---

## 4. Technical Approach

### 4.1 Crate Architecture

```
cargo-ci/
├── ci-core/           # DAG engine, task model, execution runtime
│   ├── dag/           # Compile-time (dagx-style) + runtime DAG
│   ├── task/          # Task definition, execution, evidence
│   ├── executor/      # Parallel scheduler, retry/timeout policies
│   └── storage/       # MemoryStorage, SqliteStorage traits
├── ci-cache/          # Content-addressable cache (Blake3)
│   ├── local/         # Filesystem cache
│   └── remote/        # S3-compat client (optional feature)
├── ci-affected/       # Affected computation engine
│   ├── cargo/         # cargo metadata parsing
│   ├── git/           # Git diff analysis
│   └── graph/         # Project graph + transitive closure
├── ci-dsl/            # Proc macros: #[pipeline], task!, config!
├── ci-cli/            # CLI: run, init, graph, cache, affected
├── ci-import/         # GitHub Actions YAML → Rust DSL (v0.5)
└── ci-export/         # Rust DSL → GitHub Actions YAML (v0.5)
```

### 4.2 DAG Engine Strategy

**Hybrid approach**: 
- **Compile-time**: dagx-style type-state for static pipeline structure validation
- **Runtime**: tasked-inspired dynamic DAG for conditional execution, matrix expansion, dynamic tasks

```rust
// Compile-time validated structure
#[pipeline]
struct MyPipeline { ... }  // Expands to Pipeline<Validated>

// Runtime execution with dynamic features
let dag = MyPipeline::into_dag()?;  // Runtime DAG for execution
executor.execute(dag).await?;
```

### 4.3 Dependency Inference Rules

| Source | Inferred `needs` |
|--------|------------------|
| `Cargo.toml` `[dependencies]` | `build(dep)` → `build(this)` |
| `Cargo.toml` `[dev-dependencies]` | `test(dep)` → `test(this)` |
| `Cargo.toml` `[build-dependencies]` | `build(dep)` → `build(this)` (build.rs) |
| Workspace `members` | Topological order for workspace-level tasks |
| `#[task(needs = [...])]` | Explicit override/augmentation |

### 4.4 CLI Interface

```bash
# Local development
cargo ci run                    # Run full pipeline (affected by default)
cargo ci run --task test        # Single task re-run (agent-friendly)
cargo ci run --pipeline release # Named pipeline
cargo ci graph                  # Visualize DAG (mermaid/dot/json)

# CI integration
cargo ci run --ci --evidence-jsonl evidence.jsonl

# Cache management
cargo ci cache stats
cargo ci cache prune --older-than 30d

# Affected analysis
cargo ci affected --base main --head HEAD
cargo ci affected --dry-run
```

---

## 5. MVP Scope

### 5.1 In Scope (MVP — Weeks 1-4)

| Feature | Description |
|---------|-------------|
| **Rust DSL** | `#[pipeline]` proc macro, `task!` macro, `PipelineConfig` |
| **Compile-time DAG validation** | Cycle detection, unused task warnings via type-state |
| **Local ephemeral execution** | Parallel DAG scheduler, Tokio async, colored output |
| **Basic caching** | Blake3 content-addressable, local filesystem, auto-invalidation |
| **Conventional tasks** | Auto-register `test`, `build`, `clippy`, `doc` per crate |
| **Dependency inference** | From `Cargo.toml` deps → implicit `needs` edges |
| **CLI** | `run`, `graph`, `cache`, `init` (scaffold pipeline.rs) |
| **Evidence output** | JSONL structured logs for agent consumption |

### 5.2 Out of Scope (Deferred)

| Feature | Target |
|---------|--------|
| **Durable execution (SQLite)** | v0.5 |
| **GitHub Actions YAML import/export** | v0.5 |
| **Remote caching (S3-compat)** | v0.5 |
| **Affected computation** | v0.5 (high value, separable) |
| **Distributed execution** | v1.0 |
| **Wasm plugin system** | v1.0 (eval native proc macros first) |
| **Web dashboard / TUI** | v1.0 (structured logs suffice for MVP) |
| **Secret management (built-in)** | Never — delegate to SOPS/age/Vault |

---

## 6. Benefits and Differentiation

### 6.1 vs. Rusty Orchestrator

| Dimension | rustyochestrator | cargo-ci |
|-----------|------------------|-------------------|
| Config | YAML | **Rust DSL (type-safe)** |
| DAG validation | Runtime | **Compile-time** |
| Affected computation | ❌ | **Rust-native (v0.5)** |
| Local debugging | ✅ | ✅ (identical) |
| Agent evidence | ❌ | **JSONL structured** |

### 6.2 vs. Dagger

| Dimension | Dagger | cargo-ci |
|-----------|--------|----------|
| Runtime | Container required | **Single binary, no Docker** |
| Language | Multi-language SDK | **Rust-native first** |
| Learning curve | High (new paradigm) | **Low (Rust you know)** |
| Affected computation | ❌ | **Cargo-aware (v0.5)** |

### 6.3 vs. Nx / Turborepo

| Dimension | Nx/Turborepo | cargo-ci |
|-----------|--------------|----------|
| Ecosystem | JS/TS/Go | **Rust-first (Cargo metadata)** |
| Config | JSON/YAML | **Rust DSL** |
| Local execution | ✅ | ✅ |
| Compile-time DAG | ❌ | **✅** |

### 6.4 Quantified Benefits (Projected)

| Metric | Baseline (GitHub Actions) | cargo-ci (MVP) | Improvement |
|--------|---------------------------|----------------|-------------|
| Pipeline definition lines | ~500 YAML (20 crates) | **~100 Rust** | **80% reduction** |
| CI time (full) | 25 min | 25 min (same) | — |
| CI time (affected, 1 crate changed) | 25 min | **~3 min** | **8-10x faster** |
| Local debug cycle | 15 min (push + wait) | **<30 sec** | **30x faster** |
| Boilerplate maintenance | 50+ workflow files | **1 pipeline.rs** | **Centralized** |

---

## 7. Open Questions

### 7.1 Product Decisions (Need User Input)

| # | Question | Options | Recommendation |
|---|----------|---------|----------------|
| 1 | **Primary target**: Rust-only or polyglot-first? | A) Rust-only (simpler affected) B) Polyglot (Nx-like) | **A** — Rust-native first, polyglot via plugins later |
| 2 | **GitHub Actions compatibility**: Import/export or clean break? | A) Import/export only B) Runtime compat layer | **A** — Migration path, not runtime compat |
| 3 | **Distribution**: CLI-only or embeddable library? | A) CLI only B) Library + CLI | **B** — Follows tasked/cloacina pattern |
| 4 | **Remote caching**: Built-in S3 or delegate? | A) Built-in S3 client B) Shell out to `rclone`/AWS CLI | **A** — Native, configurable endpoint |
| 5 | **Plugin system**: Wasm or native Rust? | A) Wasm (fluentci) B) Native dyn lib C) Proc macros only | **C** — Proc macros first, eval later |

### 7.2 Technical Risks

| Risk | Mitigation |
|------|------------|
| **dagx type-state too restrictive** for dynamic DAG (matrix, conditionals) | Hybrid: compile-time structure + runtime DAG (see 4.2) |
| **Cargo metadata parsing** fails on complex workspaces (path deps, optional deps) | Spike 2 days; fallback: simplified affected (direct deps only) |
| **Proc macro complexity** exceeds maintainability | Limit to `#[pipeline]` + `task!`; use builder pattern for complex config |
| **Binary size > 30MB** | `strip`, LTO, feature flags (`cache`, `affected`, `import`) |

### 7.3 Success Metrics (Post-MVP)

| Metric | Target |
|--------|--------|
| **Adoption** | 50+ GitHub stars, 3+ production users in 6 months |
| **CI time reduction** | Median 5x for affected runs on 20+ crate workspaces |
| **Boilerplate elimination** | Users report >70% fewer lines vs GitHub Actions |
| **Local debug adoption** | >50% of users run `cargo ci run` locally daily |
| **Agent integration** | 1+ AI coding agent uses evidence format natively |

---

## 8. Risks and Mitigations

| Risk | Likelihood | Impact | Mitigation |
|------|------------|--------|------------|
| **dagx integration blocks** | Medium | High | Spike week 1; fallback to tasked runtime DAG only |
| **Cargo metadata edge cases** | High | Medium | Incremental: direct deps → transitive → full graph |
| **Proc macro maintenance burden** | Medium | Medium | Keep macros minimal; delegate to builder API |
| **Community adoption vs established tools** | High | High | Focus on Rust-specific gaps (affected, type-safe); clear migration path |
| **Single maintainer burnout** | Medium | High | Open governance from v0.1; seek co-maintainers early |

---

## 9. Rollback Plan

If MVP validation fails (compile-time DAG too restrictive, affected computation incorrect, adoption < 5 users at 3 months):

1. **Pivot to library-only**: Extract `ci-core`, `ci-cache`, `ci-affected` as standalone crates
2. **Integrate with existing**: Contribute affected computation to `tasked` or `rustyochestrator`
3. **Deprecate CLI**: Focus on embeddable DAG + cache + affected as building blocks

---

## 10. Success Criteria (Proposal Gate)

This proposal is approved if:

- [ ] Problem statement resonates with 2+ Rust team leads (validated externally)
- [ ] MVP scope is achievable in 4 weeks (2 engineers)
- [ ] No "kitchen sink" features — each ties to top-3 pain points
- [ ] Hard constraints satisfied (single binary, zero deps, MIT/Apache-2.0)
- [ ] Technical approach has spike plan for dagx + Cargo metadata risks

---

## 11. Next Steps

1. **Review & approve** this proposal (this gate)
2. **Design phase**: `design.md` with architecture diagrams, module specs, data flows
3. **Tasks phase**: `tasks.md` with 2-week sprints, spikes, test strategy
4. **Implementation**: Begin with `ci-core` (DAG engine) + `ci-dsl` (proc macros)

---

*Generated from context-builder findings in `context.md` and meta-prompt requirements.*