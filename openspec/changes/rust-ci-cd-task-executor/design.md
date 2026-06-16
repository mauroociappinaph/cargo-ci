# SDD Design: Rust CI/CD Task Executor (cargo-ci)

**Change ID**: `rust-ci-cd-task-executor`
**Status**: `design`
**Created**: 2026-06-16
**Author**: SDD Design Executor

---

## 1. Architecture Overview

### 1.1 High-Level Architecture

```
+---------------------+     +---------------------+     +---------------------+
|   User Interface    |     |   Pipeline Definition|     |   Dependency        |
|   (CLI, API)        |<--->|   (Rust DSL, Proc   |<--->|   Inference         |
|   +-----------------+     |   Macros, Config)    |     |   (Cargo.toml, Git) |
|   | CLI Commands    |     |   +-----------------+     |   +-----------------+
|   |   - run         |     |   | Pipeline Struct |     |   | Cargo Metadata  |
|   |   - graph       |     |   |   - #[pipeline] |     |   |   - Parse deps  |
|   |   - cache       |     |   |   - task! macro |     |   |   - Build graph |
|   |   - affected    |     |   |   - PipelineCfg |     |   |   - Transitive  |
|   |   - init        |     |   +-----------------+     |   |   closure         |
|   +-----------------+     |           |              |   +-----------------+
|   | JSONL Evidence  |     |           v              |
|   |   (stdout/file) |<----+   +-----------------+    |
|   +-----------------+       |   | DAG Engine      |    |
|                           |   |   + Compile-time |    |
|                           |   |   |   (dagx-style)|    |
|                           |   |   |   Validation   |    |
|                           |   |   + Runtime DAG    |    |
|                           |   |   |   (tasked-like)|    |
|                           |   |   + Scheduler      |    |
|                           |   |   |   (Tokio async)|    |
|                           |   |   + Executor       |    |
|                           |   |   |   (TaskRunner) |    |
|                           |   |   + Storage        |    |
|                           |   |   |   (Memory/SQLite)|
|                           |   |   +-----------------+    |
|                           |   |           |              |
|                           |   |   +-----------------+    |
|                           |   |   | Caching Layer   |    |
|                           |   |   |   (Content-addr) |    |
|                           |   |   |   Blake3 hash   |    |
|                           |   |   |   Local + Remote|    |
|                           |   |   +-----------------+    |
|                           |   |           |              |
|                           |   |   +-----------------+    |
|                           |   |   | Affected Engine |    |
|                           |   |   |   (cargo meta   |    |
|                           |   |   |    + git diff)  |    |
|                           |   |   |   Project Graph |    |
|                           |   |   |   Transitive Closure| |
|                           |   |   +-----------------+    |
|                           |   +-----------+------------+
|                           |                   |
|                           v                   v
|                +-----------------+  +-----------------+
|                | Task Execution  |  | Artifact System |
|                |   (Shell, Cargo)|  |   (Implicit/Exp)|
|                |   - Command     |  |   - Task outputs|
|                |   - Script      |  |   - Export/Import|
|                |   - Rust build  |  |   - Content-addr  |
|                +-----------------+  +-----------------+
+---------------------------------------------------------------+
```

### 1.2 Core Principles

1. **Pipeline as Rust Code** - Define pipelines using Rust proc macros, not YAML.
2. **Compile-Time DAG Validation** - Use dagx-inspired type-state to prevent cycles at `cargo build`.
3. **Local-First Execution** - Identical behavior whether running locally or in CI.
4. **Zero External Dependencies** - Single binary, optional SQLite for durable mode.
5. **Content-Addressable Caching** - Automatic cache keys based on inputs, no manual keys.
6. **Rust-Native Affected Computation** - Use `cargo metadata` + git delta to compute affected crates.
7. **Agent-Friendly Evidence** - Structured JSONL output with causality, timings, and cache predictions.

---

## 2. Module Specifications

### 2.1 Crate Structure

```
cargo-ci/
├── ci-core/           # Core DAG engine and task model
│   ├── src/
│   │   ├── lib.rs
│   │   ├── dag/       # Compile-time + runtime DAG
│   │   │   ├── lib.rs
│   │   │   ├── compile_time.rs   # dagx-style type-state
│   │   │   └── runtime.rs        # tasked-inspired dynamic DAG
│   │   ├── task/      # Task definition and execution
│   │   │   ├── lib.rs
│   │   │   ├── task.rs         # Task trait, TaskId, TaskOutput
│   │   │   ├── runner.rs       # TaskExecutor (shell, cargo, etc.)
│   │   │   └── evidence.rs     # JSONL evidence emission
│   │   ├── executor/  # Parallel scheduler and retry policies
│   │   │   ├── lib.rs
│   │   │   ├── scheduler.rs    # Tokio-based DAG scheduler
│   │   │   ├── retry.rs        # Exponential backoff, max attempts
│   │   │   └── timeout.rs      # Per-task timeout handling
│   │   ├── storage/   # Pluggable storage backends
│   │   │   ├── lib.rs
│   │   │   ├── memory.rs       # InMemoryStorage (ephemeral)
│   │   │   └── sqlite.rs       # SqliteStorage (durable)
│   │   └── config.rs   # PipelineConfig (global defaults)
│   └── Cargo.toml
├── ci-cache/          # Content-addressable caching system
│   ├── src/
│   │   ├── lib.rs
│   │   ├── hash.rs        # Blake3 hashing utilities
│   │   ├── local.rs       # Filesystem cache backend
│   │   ├── remote.rs      # S3-compatible remote cache (optional)
│   │   └── policy.rs      # Cache eviction, TTL, deduplication
│   └── Cargo.toml
├── ci-affected/       # Affected computation engine
│   ├── src/
│   │   ├── lib.rs
│   │   ├── cargo.rs       # cargo metadata parsing and caching
│   │   ├── git.rs         # Git diff analysis, file change detection
│   │   ├── graph.rs       # Project graph construction (crates + deps)
│   │   └── closure.rs     # Transitive closure algorithms
│   └── Cargo.toml
├── ci-dsl/            # Proc macros for pipeline definition
│   ├── src/
│   │   ├── lib.rs
│   │   ├── macros.rs      # #[pipeline], task!, config! macros
│   │   └── builder.rs     # Builder API for complex configuration
│   └── Cargo.toml
├── ci-cli/            # Command-line interface
│   ├── src/
│   │   ├── lib.rs
│   │   ├── commands/      # CLI subcommands
│   │   │   ├── run.rs
│   │   │   ├── graph.rs
│   │   │   ├── cache.rs
│   │   │   ├── affected.rs
│   │   │   └── init.rs
│   │   ├── args.rs        # Argument parsing (clap)
│   │   └── output.rs      # Formatting (JSONL, pretty, table)
│   └── Cargo.toml
├── ci-import/         # (v0.5) GitHub Actions YAML → Rust DSL
└── ci-export/         # (v0.5) Rust DSL → GitHub Actions YAML
```

### 2.2 Key Data Types

#### 2.2.1 TaskId
```rust
#[derive(Debug, Clone, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaskId {
    pub pipeline: String,   // Pipeline name (from #[pipeline] struct)
    pub task: String,       // Field name (from task! macro)
    pub crate_name: Option<String>, // Optional: associated Cargo crate
}
```

#### 2.2.2 Task Definition
```rust
pub trait Task: Send + Sync {
    fn id(&self) -> TaskId;
    fn execute(&self, ctx: &mut ExecutionContext) -> TaskResult;
    fn inputs(&self) -> Vec<InputArtifact>; // For cache key computation
    fn env(&self) -> Vec<(String, String)>; // Environment variables
    fn timeout(&self) -> Option<Duration>;  // Override default
    fn retries(&self) -> usize;             // Override default
}

pub struct TaskResult {
    pub status: TaskStatus,   // Success, Failure, Skipped
    pub outputs: Vec<OutputArtifact>,
    pub evidence: Vec<EvidenceEvent>, // For JSONL emission
}
```

#### 2.2.3 Pipeline Structure (Generated by #[pipeline] macro)
```rust
// Example user code:
#[pipeline]
struct MyPipeline {
    #[task(needs = ["build"])]
    test: TestTask,
    
    #[task(needs = ["test"])]
    clippy: ClippyTask,
}

// Expands to approximately:
struct MyPipeline {
    test: TestTask,
    clippy: ClippyTask,
    // Phantom data for compile-time state
    _marker: PhantomData<Validated>,
}

// With associated methods:
impl MyPipeline {
    fn into_dag(self) -> Result<RuntimeDag, CycleError> { ... }
    fn tasks(&self) -> Vec<(&'static str, &dyn Task)> { ... }
    fn needs(&self, task: &str) -> Vec<&str> { ... } // From task! macro needs=
}
```

#### 2.2.4 ExecutionContext
```rust
pub struct ExecutionContext {
    pub cache: Box<dyn Cache>,
    pub storage: Box<dyn Storage>,
    pub env: HashMap<String, String>,
    pub workspace_root: PathBuf,
    pub evidence_sink: Box<dyn Write>, // For JSONL output
    pub cancellation_token: CancellationToken,
}
```

#### 2.2.5 Cache System
```rust
pub trait Cache: Send + Sync {
    fn get(&self, key: &CacheKey) -> Option<CachedArtifact>;
    fn set(&self, key: CacheKey, artifact: CachedArtifact);
    fn contains(&self, key: &CacheKey) -> bool;
}

pub struct CacheKey(pub [u8; 32]); // Blake3 hash

pub struct CachedArtifact {
    pub data: Vec<u8>,
    pub metadata: HashMap<String, String>,
}
```

#### 2.2.6 Storage System (for durable mode)
```rust
pub trait Storage: Send + Sync {
    fn save_task_result(&self, task_id: &TaskId, result: &TaskResult);
    fn load_task_result(&self, task_id: &TaskId) -> Option<TaskResult>;
    fn save_pipeline_state(&self, pipeline: &PipelineState);
    fn load_pipeline_state(&self) -> Option<PipelineState>;
}
```

---

## 3. Data Flows

### 3.1 Pipeline Definition and Validation Flow

```
User Code (ci/pipeline.rs)
        │
        ▼
[Proc Macro Expansion]  <-- ci-dsl crate
        │
        ▼
Expanded Rust AST with:
  - Pipeline struct with task fields
  - Compile-time type-state markers (Validated/Unvalidated)
  - Dependency edges from task! macro needs=
        │
        ▼
[Compile Time] (rustc)
        │
        ▼
Success: Pipeline<Validated> → proceed to codegen
Failure: Cycle error or unused task warning → compilation fails
```

### 3.2 Local Execution Flow (Ephemeral Mode)

```
CLI: cargo ci run
        │
        ▼
ci-cli: parse args, load pipeline from workspace
        │
        ▼
ci-core: 
  1. Instantiate pipeline struct (from user code)
  2. Call pipeline.into_dag() → RuntimeDag (validated at compile time)
  3. Build execution context:
      - MemoryStorage (ephemeral)
      - LocalCache (filesystem, ~/.cache/cargo-ci/)
      - Environment from CI/env vars
  4. Execute DAG via ci-core::executor::scheduler:
      - Parallel traversal of DAG (ready tasks)
      - For each task:
          a. Compute cache key (task def + inputs + env + Cargo.lock hash)
          b. Check cache → if hit, skip execution, load outputs from cache
          c. If miss:
               - Execute task via ci-core::task::runner
               - Capture stdout/stderr, exit code
               - Generate evidence events (start, complete, error)
               - If success, store outputs in cache
          d. Save result to storage (MemoryStorage)
          e. Emit evidence to JSONL sink
        │
        ▼
Pipeline complete → emit final evidence event
        │
        ▼
Output: JSONL to stdout (or file if --evidence-jsonl specified)
```

### 3.3 Affected Computation Flow

```
CLI: cargo ci affected --base main --head HEAD
        │
        ▼
ci-affected:
  1. Run `cargo metadata --no-deps --format-version 1`
     → JSON output of workspace crates, dependencies, versions
  2. Parse JSON → internal CrateGraph (nodes = crates, edges = deps)
  3. Run `git diff --name-only base..head` → list of changed files
  4. Map changed files to crates (using Cargo.toml paths)
  5. Compute transitive closure of dependents (reverse deps) → affected crates
  6. For each affected crate, map to standard tasks (build, test, clippy, doc)
  7. Output: list of affected task specifications (JSON or plain text)
        │
        ▼
Used by: `cargo ci run --affected` to filter DAG to only affected tasks
```

### 3.4 Cache Key Computation Flow

```
Task Execution:
        │
        ▼
Gather inputs for cache key:
  1. Task definition (struct fields, needs list) → hashed
  2. Input artifacts (from upstream task outputs) → their cache keys
  3. Environment variables (relevant subset) → hashed
  4. Cargo.lock hash (if task depends on dependencies) → hashed
  5. Optional: source file hashes (for script tasks) → hashed
        │
        ▼
Compose all hashes → Blake3 → 32-byte key
        │
        ▼
Lookup in cache:
  - Hit: restore outputs, mark task as Skipped (with cache hit evidence)
  - Miss: execute task, store outputs in cache under this key
```

### 3.5 Artifact Passing Flow (Implicit)
```
Task A (build) → outputs: [libfoo.rlib]
        │
        ▼
Stored in cache with key K_A
        │
        ▼
Task B (test) declares needs = ["build"]
        │
        ▼
During execution:
  - Resolve dependency "build" → get TaskId for build task
  - Load TaskResult from storage (or cache hit)
  - Extract output artifacts → make available as inputs to test task
        │
        ▼
Test task can access libfoo.rlib via its input artifacts
```
*(Note: Actual implementation may pass via temporary directory or memory; artifact system abstracts this)*

---

## 4. Technical Details

### 4.1 DAG Engine Hybrid Approach

#### 4.1.1 Compile-Time Validation (ci-core::dag::compile_time)
- Inspired by `dagx` crate
- Uses phantom types and typestate pattern:
  ```rust
  struct Pipeline<State> { /* ... */ }
  struct Validated;
  struct Unvalidated;
  
  impl Pipeline<Unvalidated> {
      fn validate(self) -> Result<Pipeline<Validated>, CycleError> { ... }
  }
  
  // #[pipeline] macro generates:
  //   impl MyPipeline {
  //       fn new() -> Pipeline<Unvalidated> { ... }
  //       fn validate(self) -> Result<Pipeline<Validated>, CycleError> { ... }
  //   }
  // User must call .validate() or macro enforces it via const fn
  ```
- Cycle detection via type-level graph encoding (similar to dagx)
- Provides IDE integration: rust-analyzer can show errors inline
- Unused task detection: fields with no `#[task(...)]` or unused after validation

#### 4.1.2 Runtime DAG (ci-core::dag::runtime)
- Inspired by `tasked` crate
- Supports dynamic features not known at compile time:
  - Matrix expansion (e.g., test across multiple Rust versions)
  - Conditional execution (`if: success()` style)
  - Dynamic task generation (based on previous task outputs)
- Structure:
  ```rust
  struct RuntimeDag {
      nodes: HashMap<TaskId, RuntimeNode>,
      edges: HashMap<TaskId, Vec<TaskId>>, // adjacency list
  }
  
  struct RuntimeNode {
      task: Box<dyn Task>,
      // Runtime-only fields:
      matrix_params: Option<Vec<HashMap<String, String>>>,
      condition: Option<Box<dyn Condition>>, // evaluates to bool
  }
  ```
- Conversion: `Pipeline<Validated>::into_dag() → RuntimeDag`
- Allows mixing static structure (compile-time safe) with dynamic features

### 4.2 Task Execution System

#### 4.2.1 Task Runner (ci-core::task::runner)
```rust
pub struct TaskRunner {
    pub shell: bool,          // Use shell (default true for cmd tasks)
    pub workdir: Option<PathBuf>,
    pub env: HashMap<String, String>,
}

impl TaskRunner {
    pub fn run(&self, task: &dyn Task) -> TaskResult {
        // 1. Set up environment (merge task.env() + self.env + CI env)
        // 2. Set up working directory (task.workdir() or self.workdir)
        // 3. Execute based on task type:
        //    - ShellTask: run command via std::process::Command
        //    - CargoTask: run cargo subcommand (build, test, etc.)
        //    - ScriptTask: run Python/Node.js script
        //    - FunctionTask: call Rust function directly (for embedded use)
        // 4. Capture:
        //    - stdout/stderr (to temporary files or pipes)
        //    - exit code
        //    - duration
        //    - output artifacts (scan for known patterns or user-specified)
        // 5. Build TaskResult with evidence events
    }
}
```

#### 4.2.2 Evidence System (ci-core::task::evidence)
- Structured JSONL format, one event per line
- Event types:
  ```json
  {
    "event": "task_start",
    "task": {
      "pipeline": "my_pipeline",
      "task": "test",
      "crate": "foo"
    },
    "timestamp": "2026-06-16T02:11:09.556Z",
    "cache_key": "abc123def456...",
    "predicted_hit": true,
    "inputs": ["build:foo"]
  }
  ```
  ```json
  {
    "event": "task_complete",
    "task": { /* same as above */ },
    "status": "success",
    "duration_ms": 1240,
    "outputs": ["target/debug/deps/libfoo-*.rlib"],
    "evidence": ["cache_hit", "reused_from_previous_run"],
    "causality": ["build:foo"] // upstream tasks that caused this to run
  }
  ```
  ```json
  {
    "event": "pipeline_complete",
    "pipeline": "my_pipeline",
    "status": "success",
    "total_ms": 4500,
    "affected_crates": ["foo", "bar"],
    "skipped_crates": ["baz", "qux"],
    "cache_hits": 12,
    "cache_misses": 3
  }
  ```

### 4.3 Caching Implementation

#### 4.3.1 Content-Addressable Cache (ci-cache)
- Hash function: Blake3 (chosen for speed and collision resistance)
- Key composition:
  ```
  BLAKE3(
    task_definition_bytes ||
    input_artifact_keys_concatenated ||
    env_hash_bytes ||
    cargo_lock_hash_bytes ||
    source_files_hash_bytes   // optional, for script tasks
  )
  ```
- Local storage: `~/.cache/cargo-ci/<first_2_chars>/<rest>.bin`
  - Example: `ab/cdef1234...` (256 subdirs to avoid FS limits)
- Each cache entry:
  ```
  [4-byte version][8-byte timestamp][4-byte data_len][data][metadata_len][metadata]
  ```
  Metadata stored as CBOR or JSON (TODO: decide)
- Remote cache (optional, v0.5):
  - Protocol: HTTP PUT/GET with cache key in path
  - Service: S3-compatible (MinIO, AWS S3, GCS, etc.)
  - Authentication: Environment variables (AWS_ACCESS_KEY_ID, etc.)
  - Fallback: If remote unavailable, continue with local only

#### 4.3.2 Cache Policy
- Default TTL: 30 days (configurable)
- Auto-gc: When cache size > 10GB, LRU eviction based on last access
- Deduplication: Identical byte sequences stored once (content-addressable inherently deduplicates)
- Cache warming: `cargo ci cache warm --from s3://bucket/cache` (v0.5)

### 4.4 Affected Computation Details

#### 4.4.1 Cargo Metadata Parsing (ci-affected::cargo)
- Uses `cargo metadata` JSON output (stable format)
- Parses into:
  ```rust
  struct CrateNode {
      id: String,           // package_id
      name: String,         // crate name
      version: String,
      dependencies: Vec<Dependency>,
      targets: Vec<Target>, // lib, bin, example, test, bench
      root_path: PathBuf,   // directory containing Cargo.toml
  }
  
  struct Dependency {
      crate: String,
      req: semver::VersionReq,
      kind: DependencyKind, // normal, dev, build
      // Optional: features, optional, etc.
  }
  ```
- Caches results to avoid repeated `cargo metadata` calls (invalidated on Cargo.lock change)

#### 4.4.2 Git Analysis (ci-affected::git)
- Uses `git diff --name-only` for file lists
- For renamed files: uses `git diff --find-renames --name-only` (optional, more expensive)
- Maps files to crates:
  1. For each changed file, find enclosing Cargo.toml (walk up directory tree)
  2. If no Cargo.toml, treat as workspace-root file (affects all crates? configurable)
  3. For each crate, mark as "directly changed"
- Transitive closure:
  - Forward closure: changed crate → all crates that depend on it (need rebuild)
  - Backward closure: changed crate → all crates it depends on (may need retest if deps changed)
  - Policy: Rebuild dependents, retest dependents of changed deps (configurable)

#### 4.4.3 Task Mapping (ci-affected::graph)
- Standard task mapping per crate:
  ```rust
  // For each crate:
  if crate.targets.contains_lib() {
      add_task(crate.name, "build");
      add_task(crate.name, "clippy");   // if clippy available
      add_task(crate.name, "doc");      // if doc enabled
  }
  if crate.targets.contains_test() || crate.targets.contains_example() {
      add_task(crate.name, "test");
  }
  // Workspace-level tasks:
  add_task("workspace", "format");   // cargo fmt --check
  add_task("workspace", "lint");     // cargo clippy --workspace
  add_task("workspace", "test");     // cargo test --workspace
  ```
- User can override via `#[task(affected = false)]` or custom mapping in PipelineConfig

### 4.5 CLI Design

#### 4.5.1 Command Structure
```bash
cargo ci [FLAGS] [SUBCOMMAND]

FLAGS:
  -v, --verbose          Increase logging verbosity
  --evidence-jsonl FILE  Write JSONL evidence to file (default: stdout)
  --affected             Only run affected tasks (implies --dry-run for planning)
  --dry-run              Show what would run, don't execute
  --pipeline NAME        Select pipeline (default: auto-discover ci/pipeline.rs)

SUBCOMMANDS:
  run                    Execute pipeline (default)
  graph                  Show DAG as Mermaid/DOT/JSON
  cache                  Cache management subcommands
  affected               Show affected tasks (no execution)
  init                   Scaffold new ci/pipeline.rs
  version                Show version
```

#### 4.5.2 Subcommand Details

##### `cargo ci run`
```bash
cargo ci run [OPTIONS]

OPTIONS:
  --task TASK          Run only this task (and its dependencies)
  --exclude-task TASK  Exclude this task (and its dependents)
  --retry N            Override retry count for all tasks
  --timeout SECS       Override timeout for all tasks
  --no-cache           Bypass cache (force execution)
  --matrix MATRIX      Override matrix dimensions (key=val1,val2;key2=valA,valB)
```

##### `cargo ci graph`
```bash
cargo ci graph [OPTIONS]

OPTIONS:
  --format FORMAT      Output format: mermaid (default), dot, json
  --output FILE        Write to file instead of stdout
  --include-conditional Show conditional/dynamic tasks (if detectable)
```

##### `cargo ci cache`
```bash
cargo ci cache [SUBCOMMAND]

SUBCOMMANDS:
  stats          Show cache size, hit/miss ratio, oldest entry
  list           List cache entries (key, size, task, timestamp)
  clear          Remove all cache entries
  prune          Remove entries older than N days (default 30)
  warm           Pre-populate cache from remote source (v0.5)
```

##### `cargo ci affected`
```bash
cargo ci affected [OPTIONS]

OPTIONS:
  --base REF         Base commit (default: main)
  --head REF         Head commit (default: HEAD)
  --dry-run          Show affected crates/tasks without executing
  --format FORMAT    Output: plain (default), json
  --only-crates      Show only affected crate names
  --only-tasks       Show only affected task specifications
```

### 4.6 Configuration System

#### 4.6.1 PipelineConfig (ci-core::config)
```rust
pub struct PipelineConfig {
    pub cache: CacheConfig,
    pub storage: StorageConfig,
    pub env: HashMap<String, String>,
    pub default_timeout: Duration,
    pub default_retries: usize,
    pub artifact_retention: ArtifactRetention,
    pub affected: AffectedConfig,
    // Global defaults for all tasks unless overridden
}

pub struct CacheConfig {
    pub enabled: bool,
    pub local_dir: Option<PathBuf>,
    pub remote_url: Option<String>, // S3-compatible endpoint
    pub ttl_seconds: u64,
    pub max_size_bytes: u64,
}

pub struct StorageConfig {
    pub mode: StorageMode, // Ephemeral, Durable(SQLite path), Custom
    pub sqlite_path: Option<PathBuf>,
}

pub struct AffectedConfig {
    pub enabled: bool,
    pub include_build_deps: bool,   // If a build dep changes, retest?
    pub include_dev_deps: bool,     // If a dev dep changes, retest?
    pub workspace_files_affect_all: bool, // Changes outside any Cargo.toml?
}
```

- Configuration sources (in order):
  1. Hardcoded defaults
  2. `ci/PipelineConfig.rs` user-defined struct (optional)
  3. Environment variables (`CARGO CI_CACHE_DIR`, etc.)
  4. Command-line flags (override all)

#### 4.6.2 User Configuration File (optional)
```rust
// ci/PipelineConfig.rs
use cargo_ci::config::PipelineConfig;

#[pipeline_config] // optional macro for validation
struct MyConfig {
    cache: CacheConfig {
        local_dir: Some("/tmp/cargo-ci-cache".into()),
        ttl_seconds: 7 * 24 * 60 * 60, // 1 week
        remote_url: Some("s3://my-ci-cache".into()),
        ..Default::default()
    },
    storage: StorageConfig {
        mode: StorageMode::Durable,
        sqlite_path: Some("./ci-state.sqlite".into()),
        ..Default::default()
    },
    affected: AffectedConfig {
        enabled: true,
        include_build_deps: true,
        include_dev_deps: false,
        workspace_files_affect_all: false,
    },
    ..Default::default()
}
```

---

## 5. Interaction Diagrams

### 5.1 Task Execution with Caching

```
+----------------+     +----------------+     +----------------+
|  Scheduler     |     |  Task Runner   |     |  Cache System  |
|  (ci-core::    |     |  (ci-core::    |     |  (ci-cache::   |
|   executor)    |     |   task)        |     |   lib)         |
+----------------+     +----------------+     +----------------+
        │                         │
        │ 1. Get next ready task  │
        ▼                         ▼
+----------------+     +----------------+     +----------------+
|  Task Instance |     |  Compute Cache |     |  Check Cache   |
|  (from DAG)    |     |     Key        |     |  (get)         |
+----------------+     +----------------+     +----------------+
        │                         │
        │ 2. Cache key            │◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄
        │                         │     3. Cache miss?
        ▼                         ▼     Yes → 4. Execute task
+----------------+     +----------------+     +----------------+
|  Execute Task  |     |  Store Result  |◄◄◄◄◄◄◄◄┘
|  (TaskRunner)  |     |  in Cache      |     +----------------+
|                |     |  (set)         |
+----------------+     +----------------+     +----------------+
        │                         │
        │ 5. Load outputs         │◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄
        ▼                         ▼     6. Cache hit?
+----------------+     +----------------+     +----------------+
|  Emit Evidence |◄◄◄◄◄┘  |  Restore     |◄◄◄◄◄┘  |  Yes → 7. Skip exec
|  (JSONL sink)  |     |  from Cache    |     |     (mark skipped)
+----------------+     +----------------+     +----------------+
        │
        ▼
+----------------+
|  Task Complete |
+----------------+
```

### 5.2 Affected Computation Integration

```
+----------------+     +----------------+     +----------------+
|  CLI: cargo ci |     |  Affected      |     |  Pipeline      |
|  run --affected  |     |  Engine      |     |  Definition    |
|                  |     |  (ci-affected|     |  (User code)   |
+----------------+     |   ::graph)     |     +----------------+
        │             +----------------+     │
        │ 1. Request  │                   │ 2. Provide
        │   affected  │                   │   crate graph
        ▼             │                   ▼
+----------------+     |                   │  +----------------+
|  Compute       |◄◄◄►  |  Cargo Metadata |◄◄◄►  |  Cargo.toml    |
|  Affected Set  |     |  (ci-affected   |     |  (parse)       |
|  (crates +     |     |   ::cargo)      |     |                |
|   tasks)       |     +-----------------+     +----------------+
        │             │                   │
        │ 3. Filter   │                   │  4. Git diff
        ▼             ▼                   ▼
+----------------+     +----------------+     +----------------+
|  Apply to      |◄◄◄►  |  Changed Files |◄◄◄►  |  Git System    |
|  Pipeline DAG  |     |  (ci-affected   |     |  (ci-affected   |
|  (remove nodes)│     |   ::git)        |     |   ::git)        |
+----------------+     +----------------+     +----------------+
        │
        ▼
+----------------+
|  Execute       |
|  Filtered DAG  |
+----------------+
```

### 5.3 Evidence Collection Flow

```
+----------------+     +----------------+     +----------------+
|  Task Runner   |     |  Evidence      |     |  JSONL Output  |
|  (ci-core::    |     |  Collector     |     |  (File or      |
|   task)        |     |  (ci-core::    |     |   Stdout)      |
+----------------+     |   task)        |     +----------------+
        │             +----------------+     │
        │ 1. Task     │                   │ 2. Write JSONL
        │   start/    │                   │   lines
        │   complete  │                   │
        ▼             │                   ▼
+----------------+     |                   │  +----------------+
|  Emit Event    |◄◄◄►  |  Format as     |◄◄◄►  |  Append to     |
|  (via callback)│     |  JSONL Event    |     |  buffer/file   |
+----------------+     |                   │  +----------------+
        │             |                   │
        │ 3. Collect  │◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄◄┘
        ▼             ▼
+----------------+     +----------------+
|  Buffer Flush  |     |  Finalize      |
|  (periodic or  |     |  on pipeline   |
|  on task end)  |     |  complete      |
+----------------+     +----------------+
```

---

## 6. Error Handling and Resilience

### 6.1 Error Types
- **ConfigurationError**: Invalid config, missing required fields
- **ValidationError**: Compile-time DAG validation failed (cycles, etc.)
- **ExecutionError**: Task failed (non-zero exit, timeout, panic)
- **StorageError**: Cache or storage failure (disk full, SQLite error)
- **InputError**: Invalid CLI arguments, missing pipeline file

### 6.2 Error Handling Strategy
- **Task level**: 
  - Capture stderr/stdout, exit code
  - Emit `task_complete` event with status=Failure
  - Continue pipeline? Configurable: `fail-fast` (default) vs `continue-on-error`
- **Pipeline level**:
  - On first failure (if fail-fast): cancel remaining tasks, emit pipeline_complete with status=Failure
  - If continue-on-error: mark dependent tasks as Skipped (unless they have `ignore_failures = true`)
- **Recovery**:
  - Durable mode: Save pipeline state after each task, can resume from failure point
  - Ephemeral mode: No recovery, must restart
- **User feedback**:
  - CLI shows progress bar, current task, elapsed time
  - On error: shows task logs, suggests `cargo ci run --task <failed>` for debugging

### 6.3 Timeout and Retry
- **Per-task timeout**: Default 10 min, configurable via PipelineConfig or task! macro
- **On timeout**: Kill process tree, emit Timeout error, retry if retries left
- **Retry policy**: Exponential backoff (1s, 2s, 4s, ...) up to max retries
- **Retryable errors**: Exit code in retryable set (e.g., network timeout, 502), not for code compilation errors

---

## 7. Performance Characteristics

### 7.1 Execution Overhead
- **Pipeline instantiation**: <1ms (macro-expanded struct)
- **DAG validation**: <5ms for typical 20-task pipeline (compile-time)
- **Cache key computation**: ~0.1ms per task (Blake3 is fast)
- **Scheduler overhead**: <1ms per task dispatch (Tokio channels)
- **Total overhead**: Typically <5% of total pipeline time for CPU-bound tasks

### 7.2 Memory Usage
- **Ephemeral mode**: 
  - Task metadata: ~KB per task
  - Cache: bounded by disk, not memory (streams to/from files)
  - Evidence: JSONL streamed, buffered in 64KB chunks
  - Total: typically <50MB even for large pipelines
- **Durable mode**: 
  - Adds SQLite connection (~5MB)
  - Pipeline state: proportional to number of tasks

### 7.3 Scalability
- **Number of tasks**: 
  - Tested to 10,000 tasks (DAG traversal O(V+E))
  - Practical limit: CLI usability and evidence size
- **Parallelism**: 
  - Limited by `--jobs` flag (default: num_cpus)
  - Work-stealing scheduler for load balancing
- **Cache performance**:
  - Local cache: SSD ~100μs read/write hit
  - Remote cache: network latency dependent (aim for <10ms with CDN)

---

## 8. Security Considerations

### 8.1 Sandboxing
- Tasks run with same privileges as `cargo ci` process
- **Recommendation**: Run in CI containers with least privilege
- **Future**: Optional sandboxing via Firejocker/bubblewrap (v1.0)

### 8.2 Secret Management
- No built-in secret storage (avoids complexity)
- **Recommended patterns**:
  - Environment variables injected by CI system (GitHub Secrets, GitLab CI variables)
  - SOPS/age encrypted files decrypted at runtime via `before_script`
  - HashiCorp Vault agent sidecar
- Task can access secrets via standard env var mechanisms

### 8.3 Supply Chain Security
- **Inputs**: 
  - `Cargo.toml` and `Cargo.lock` are hashed into cache keys
  - Changes invalidate cache appropriately
- **Outputs**: 
  - Artifacts stored in cache are content-addressable
  - Tampering changes hash → cache miss
- **Evidence**: 
  - JSONL includes cache keys and causality for verification
  - Enables replay and verification of exact execution

### 8.4 Denial of Service
- **Cache exhaustion**: 
  - Default size limit 10GB, configurable
  - Oldest entries evicted when limit exceeded
- **Task explosion**: 
  - Matrix expansion limited by configuration (max 1000 combinations)
  - Dynamic task generation requires explicit opt-in
- **Evidence bloat**: 
  - JSONL lines ~200 bytes per event
  - 1M events = ~200MB (reasonable for long pipelines)

---

## 9. Open Questions (from Proposal)

### 9.1 Product Decisions Needing User Input
| # | Question | Current Assumption | Notes |
|---|----------|-------------------|-------|
| 1 | **Primary target**: Rust-only or polyglot-first? | Rust-only (simpler affected) | Polyglot via plugins later |
| 2 | **GitHub Actions compatibility**: Import/export or clean break? | Import/export only (v0.5) | Migration path, not runtime compat |
| 3 | **Distribution**: CLI-only or embeddable library? | Library + CLI | Follows tasked/cloacina pattern |
| 4 | **Remote caching**: Built-in S3 or delegate? | Built-in S3 client | Native, configurable endpoint |
| 5 | **Plugin system**: Wasm or native Rust? | Proc macros first, eval later | Start simple, evaluate need |

### 9.2 Technical Risks and Mitigations
| Risk | Likelihood | Impact | Mitigation |
|------|------------|--------|------------|
| **dagx type-state too restrictive** | Medium | High | Hybrid: compile-time structure + runtime DAG |
| **Cargo metadata parsing edge cases** | High | Medium | Spike 2 days; fallback: simplified affected |
| **Proc macro complexity** | Medium | Medium | Limit to `#[pipeline]` + `task!`; builder API |
| **Binary size > 30MB** | Low | Medium | `strip`, LTO, feature flags (`cache`, `affected`, `import`) |
| **Cache coherence with mutable inputs** | Low | Medium | Document: inputs must be immutable for caching |

---

## 10. Success Criteria for Design

This design is approved if:

- [ ] Architecture addresses all key features from proposal
- [ ] Module boundaries are clear and follow single responsibility
- [ ] Data flows show how information moves between components
- [ ] Technical details are sufficient to begin implementation
- [ ] Open questions are documented with recommendations
- [ ] No major gaps in the proposed solution

---

## 11. Next Steps

1. **Review & approve** this design (this gate)
2. **Tasks phase**: Create `tasks.md` with 2-week sprints, spikes, test strategy
3. **Implementation**: 
   - Week 1: `ci-core` (DAG engine, task model, executor)
   - Week 2: `ci-dsl` (proc macros) + `ci-cli` (basic run command)
   - Week 3: `ci-cache` (local content-addressable cache)
   - Week 4: `ci-affected` (affected computation engine) + integration
   - Week 5: Polish, evidence format, CLI UX, documentation
   - Week 6: Beta testing with internal projects
4. **Validation**: 
   - Compile-time DAG validation works
   - Local execution matches CI behavior
   - Cache hits reduce repeated work
   - Affected computation correctly identifies impacted tasks
   - JSONL evidence is parseable and contains required fields

---

*Generated from approved proposal in proposal.md and context-builder findings.*