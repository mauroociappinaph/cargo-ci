# SDD Tasks: Rust CI/CD Task Executor (cargo-ci)

**Change ID**: `rust-ci-cd-task-executor`
**Status**: `tasks` (Completed: 2026-06-16)
**Created**: 2026-06-16
**Author**: SDD Tasks Executor

---

## Overview

This document breaks down the implementation of `cargo-ci` into manageable tasks with estimates, dependencies, and review workload forecasts. The work is organized into 6-week sprints based on the design document.

### Estimated Total Effort: 6 weeks (30 workdays)
### Team Size: 2 engineers (full-time)
### Review Workload Forecast: ~400 lines changed per PR (within limit)

---

## Sprint 1: Foundation (Week 1-2)
**Focus**: Core DAG engine, task model, and basic CLI infrastructure

### Task 1.1: Project Setup and Configuration
- Initialize cargo workspace with crates: ci-core, ci-cache, ci-affected, ci-dsl, ci-cli
- Set up common dependencies (serde, tokio, blake3, etc.)
- Create basic Cargo.toml files for each crate
- Configure rustfmt, clippy, and CI workflow (GitHub Actions)
- **Estimate**: 0.5 days
- **Dependencies**: None
- **Review Impact**: Low (~20 lines)

### Task 1.2: Core Task Trait and Types
- Implement TaskId struct with pipeline, task, and crate_name fields
- Define Task trait with execute, inputs, env, timeout, retries methods
- Define TaskResult struct with status, outputs, evidence
- Define TaskStatus enum (Success, Failure, Skipped)
- Implement basic EvidenceEvent enum for JSONL output
- **Estimate**: 1.5 days
- **Dependencies**: Task 1.1
- **Review Impact**: Medium (~80 lines)

### Task 1.3: Task Runner Implementation
- Create ShellTaskRunner for executing shell commands
- Create CargoTaskRunner for executing cargo subcommands (build, test, etc.)
- Implement environment variable handling
- Implement working directory handling
- Capture stdout/stderr, exit code, and duration
- **Estimate**: 2 days
- **Dependencies**: Task 1.2
- **Review Impact**: Medium (~100 lines)

### Task 1.4: Basic DAG Engine (Runtime)
- Implement RuntimeDag struct with nodes and edges
- Implement RuntimeNode with task and optional dynamic features
- Implement basic topological sort for execution ordering
- Implement parallel execution using Tokio (work-stealing scheduler)
- Add basic error handling for task failures
- **Estimate**: 2.5 days
- **Dependencies**: Task 1.3
- **Review Impact**: Medium (~120 lines)

### Task 1.5: CLI Framework and Basic Commands
- Set up clap for command-line argument parsing
- Implement `cargo ci run` command (basic version)
- Implement `cargo ci version` command
- Add logging infrastructure (env_logger or tracing)
- Create basic help text and error handling
- **Estimate**: 1.5 days
- **Dependencies**: Task 1.4
- **Review Impact**: Low (~60 lines)

**Sprint 1 Total**: 8 days | **Review Forecast**: ~380 lines

---

## Sprint 2: Compile-Time Validation and Proc Macros (Week 3)
**Focus**: Compile-time DAG validation, pipeline definition macros

### Task 2.1: Compile-Time DAG Validation (Phase 1)
- Research and implement phantom type pattern for Pipeline struct
- Create Validated and Unvalidated marker structs
- Implement basic structure validation (no cycles detection simplified for MVP)
- **Estimate**: 2 days
- **Dependencies**: Sprint 1 completion
- **Review Impact**: Medium (~100 lines) - complex logic

### Task 2.2: Pipeline Proc Macro
- Implement #[pipeline] procedural macro
- Generate Pipeline struct with task fields from user-defined struct
- Add phantom type marker for compile-time state
- Generate associated methods (new, validate, into_dag, tasks, needs)
- **Estimate**: 2.5 days
- **Dependencies**: Task 2.1
- **Review Impact**: High (~150 lines) - macro complexity

### Task 2.3: Task Proc Macro
- Implement task! procedural macro
- Parse needs= parameter and store as metadata
- Generate field accessors for task instances
- **Estimate**: 1.5 days
- **Dependencies**: Task 2.2
- **Review Impact**: Medium (~80 lines)

### Task 2.4: Integration Test for Compile-Time Validation
- Create test pipeline with valid DAG
- Create test pipeline with cycle (should fail to compile)
- Create test pipeline with unused task (should warn)
- Verify error messages are clear and helpful
- **Estimate**: 1 day
- **Dependencies**: Task 2.3
- **Review Impact**: Low (~40 lines)

**Sprint 2 Total**: 7 days | **Review Forecast**: ~370 lines

---

## Sprint 3: Caching System and Storage (Week 4)
**Focus**: Content-addressable caching, storage backends

### Task 3.1: Cache Key Computation
- Implement Blake3 hashing (using blake3 crate)
- Define CacheKey struct (32-byte array)
- Implement hash composition: task def + input artifacts + env + Cargo.lock
- Handle optional source file hashing for script tasks
- **Estimate**: 1.5 days
- **Dependencies**: Sprint 2 completion
- **Review Impact**: Low (~60 lines)

### Task 3.2: Local Cache Backend
- Implement filesystem cache with subdirectory structure (first 2 hex chars)
- Design cache entry format: version, timestamp, data length, data, metadata
- Implement get, set, contains methods
- Add basic cache hit/miss statistics
- **Estimate**: 2 days
- **Dependencies**: Task 3.1
- **Review Impact**: Medium (~100 lines)

### Task 3.3: Cache Policy and Management
- Implement TTL-based expiration (default 30 days)
- Implement LRU eviction when cache exceeds size limit (default 10GB)
- Add cache warming capability (placeholder for v0.5)
- Implement cache pruning (remove old entries)
- **Estimate**: 1.5 days
- **Dependencies**: Task 3.2
- **Review Impact**: Low (~80 lines)

### Task 3.4: Storage System (Memory and SQLite)
- Define Storage trait with save/load task result and pipeline state
- Implement InMemoryStorage (ephemeral mode)
- Implement SqliteStorage (durable mode) with SQLite database
- Add migration strategy for schema changes
- **Estimate**: 2 days
- **Dependencies**: Task 3.3
- **Review Impact**: Medium (~100 lines)

**Sprint 3 Total**: 7 days | **Review Forecast**: ~340 lines

---

## Sprint 4: Affected Computation Engine (Week 5)
**Focus**: Rust-native affected computation using cargo metadata and git

### Task 4.1: Cargo Metadata Parsing
- Run `cargo metadata --no-deps --format-version 1` and parse JSON
- Define CrateNode struct with id, name, version, dependencies, targets, root_path
- Define Dependency struct with crate, version req, kind (normal/dev/build)
- Implement caching of metadata results (invalidated on Cargo.lock change)
- **Estimate**: 2 days
- **Dependencies**: Sprint 3 completion
- **Review Impact**: Medium (~100 lines)

### Task 4.2: Git Analysis and File Mapping
- Implement git diff --name-only execution
- Map changed files to crates by finding enclosing Cargo.toml
- Handle workspace-root files (configurable whether they affect all crates)
- Add support for rename detection (optional, more expensive)
- **Estimate**: 1.5 days
- **Dependencies**: Task 4.1
- **Review Impact**: Low (~70 lines)

### Task 4.3: Transitive Closure and Task Mapping
- Implement forward closure (changed crate → dependents that need rebuild)
- Implement backward closure (changed crate → dependencies that may need retest)
- Define policy: rebuild dependents, retest dependents of changed deps
- Map crates to standard tasks: build, test, clippy, doc per crate
- Add workspace-level tasks: fmt, lint, test
- **Estimate**: 2 days
- **Dependencies**: Task 4.2
- **Review Impact**: Medium (~100 lines)

### Task 4.4: Integration with DAG Engine
- Modify CLI to accept --affected flag
- Integrate affected computation output to filter DAG before execution
- Implement --dry-run mode for affected computation only
- Add CLI subcommand `cargo ci affected` to show affected tasks
- **Estimate**: 1.5 days
- **Dependencies**: Task 4.3
- **Review Impact**: Low (~60 lines)

**Sprint 4 Total**: 7 days | **Review Forecast**: ~330 lines

---

## Sprint 5: CLI Polish, Evidence Format, and Integration (Week 6)
**Focus**: CLI user experience, structured evidence, final integration

### Task 5.1: JSONL Evidence System
- Define structured JSONL event types: task_start, task_complete, pipeline_complete
- Implement evidence emission from task runner (start, complete, error)
- Include cache hit/miss prediction and actual results
- Include causality tracking (upstream tasks that caused this to run)
- Support output to stdout or file via --evidence-jsonl flag
- **Estimate**: 2 days
- **Dependencies**: Sprint 4 completion
- **Review Impact**: Medium (~90 lines)

### Task 5.2: CLI Enhancements and UX
- Add progress bar indicating current task and overall progress
- Implement colored output for task status (success/failure/skipped)
- Add verbose logging mode (-v, --verbose)
- Implement task filtering: --task, --exclude-task
- Add timeout and retry overrides via command line
- Add --no-cache flag to bypass cache
- **Estimate**: 2 days
- **Dependencies**: Task 5.1
- **Review Impact**: Medium (~100 lines)

### Task 5.3: End-to-End Integration Testing
- Create test workspace with multiple crates and dependencies
- Test basic pipeline execution with caching
- Test affected computation with various change scenarios
- Test cache hits/misses and correctness
- Test JSONL evidence output validity
- Test error handling and recovery scenarios
- **Estimate**: 2 days
- **Dependencies**: Task 5.2
- **Review Impact**: Low (~50 lines) - mostly test code

### Task 5.4: Documentation and Release Preparation
- Create README.md with usage examples
- Create CONTRIBUTING.md for developers
- Add license files (MIT/Apache-2.0 dual license)
- Create changelog and versioning strategy
- Prepare publishing to crates.io (workspace metadata)
- **Estimate**: 1 day
- **Dependencies**: Task 5.3
- **Review Impact**: Low (~30 lines)

**Sprint 5 Total**: 7 days | **Review Forecast**: ~270 lines

---

## Review Workload Forecast Summary

| Sprint | Estimated Days | Review Forecast (lines) | Notes |
|--------|----------------|-------------------------|-------|
| 1 | 8 | ~380 lines | Foundation - highest review due to new concepts |
| 2 | 7 | ~370 lines | Macros - complex but localized |
| 3 | 7 | ~340 lines | Caching - straightforward implementations |
| 4 | 7 | ~330 lines | Affected computation - moderate complexity |
| 5 | 7 | ~270 lines | Polish and integration - lower review |
| **Total** | **36 days** | **~1690 lines** | **Average ~280 lines/PR** |

### PR Strategy
- Aim for 2-3 PRs per week (every 3-4 days)
- Each PR targeting ~300-400 lines changed
- Larger tasks (like macros) may warrant smaller, more frequent PRs
- Use draft PRs for work-in-progress with feedback requests
- Ensure each PR is independently reviewable and testable

### Dependencies Between Sprints
- Sprint 2 depends on Sprint 1 (core types and task runner)
- Sprint 3 depends on Sprint 2 (needs caching interface defined)
- Sprint 4 depends on Sprint 3 (needs storage for state)
- Sprint 5 depends on all previous sprints (final integration)

---

## Open Questions and Deferred Features

Based on the design document, these features are explicitly deferred to later versions:

### Deferred to v0.5:
- Durable execution (SQLite storage mode) - Partially in Sprint 3
- GitHub Actions YAML import/export (ci-import and ci-export crates)
- Remote caching (S3-compatible) - Partially in Sprint 3
- Full affected computation (including dev/build dep options) - Partially in Sprint 4

### Deferred to v1.0:
- Distributed execution (multi-machine via work-stealing)
- Wasm plugin system (evaluate native proc macros first)
- Web dashboard or advanced TUI (structured logs sufficient for MVP)
- Built-in secret management (delegate to SOPS/age/Vault)

These deferrals help keep the MVP focused and within the 6-week timeline.

---

## Success Criteria

This task plan is considered complete when:

1. All tasks are implemented and tested
2. The compiler catches DAG cycles at compile time via #[pipeline] macro
3. Local execution behaves identically to CI execution (ephemeral mode)
4. Content-addressable caching correctly skips unchanged work
5. Affected computation correctly identifies impacted crates/tasks
6. JSONL evidence output is parseable and contains required fields
7. CLI provides helpful error messages and usage documentation
8. Binary size is reasonable (<30MB stripped)
9. No major gaps remain from the approved design

---

## Next Steps

1. **Review & approve** this tasks.md file (this gate)
2. **Begin implementation** with Sprint 1, Task 1.1
3. **Daily standups** to track progress and adjust estimates
4. **Weekly retrospectives** to improve process
5. **Merge to main** only after successful review and testing
6. **Prepare for design review** after Sprint 2 (compile-time validation)
7. **Prepare for implementation review** after Sprint 4 (affected computation)

---

*Task phase completed: 2026-06-16*
*Ready to proceed to apply phase upon approval.*

*Generated from approved design in design.md and following the established SDD workflow.*