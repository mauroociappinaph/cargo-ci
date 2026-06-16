use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::time::Duration;

/// Unique identifier for a task within a pipeline.
#[derive(Debug, Clone, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct TaskId {
    pub pipeline: String,   // Pipeline name (from #[pipeline] struct)
    pub task: String,       // Field name (from task! macro)
    pub crate_name: Option<String>, // Optional: associated Cargo crate
}

impl TaskId {
    pub fn new(pipeline: impl Into<String>, task: impl Into<String>, crate_name: Option<String>) -> Self {
        Self {
            pipeline: pipeline.into(),
            task: task.into(),
            crate_name,
        }
    }
}

/// Trait that defines a unit of work in the CI/CD pipeline.
pub trait Task: Send + Sync {
    /// Returns the unique identifier for this task.
    fn id(&self) -> TaskId;

    /// Execute the task with the given context.
    fn execute(&self, ctx: &mut ExecutionContext) -> TaskResult;

    /// Input artifacts used for cache key computation.
    fn inputs(&self) -> Vec<InputArtifact>;

    /// Environment variables for this task.
    fn env(&self) -> Vec<(String, String)>;

    /// Override default timeout.
    fn timeout(&self) -> Option<Duration>;

    /// Override default retry count.
    fn retries(&self) -> usize;
}

/// Result of executing a task.
#[derive(Debug, Clone)]
pub struct TaskResult {
    pub status: TaskStatus,
    pub outputs: Vec<OutputArtifact>,
    pub evidence: Vec<EvidenceEvent>,
}

impl TaskResult {
    pub fn success(outputs: Vec<OutputArtifact>, evidence: Vec<EvidenceEvent>) -> Self {
        Self {
            status: TaskStatus::Success,
            outputs,
            evidence,
        }
    }

    pub fn failure(evidence: Vec<EvidenceEvent>) -> Self {
        Self {
            status: TaskStatus::Failure,
            outputs: Vec::new(),
            evidence,
        }
    }

    pub fn skipped(evidence: Vec<EvidenceEvent>) -> Self {
        Self {
            status: TaskStatus::Skipped,
            outputs: Vec::new(),
            evidence,
        }
    }
}

/// Status of a task execution.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    /// Task executed successfully.
    Success,
    /// Task failed (non-zero exit, timeout, panic, etc.).
    Failure,
    /// Task was skipped (e.g., due to cache hit and no side effects).
    Skipped,
}

/// An artifact that is an input to a task (used for cache key).
#[derive(Debug, Clone)]
pub struct InputArtifact {
    pub key: String,   // Identifier for the artifact (e.g., file path, content hash)
    pub value: Vec<u8>, // Content of the artifact (for hashing)
}

impl InputArtifact {
    pub fn new<K: Into<String>, V: Into<Vec<u8>>>(key: K, value: V) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// An artifact that is an output of a task.
#[derive(Debug, Clone)]
pub struct OutputArtifact {
    pub key: String,   // Identifier for the artifact
    pub value: Vec<u8>, // Content of the artifact
}

impl OutputArtifact {
    pub fn new<K: Into<String>, V: Into<Vec<u8>>>(key: K, value: V) -> Self {
        Self {
            key: key.into(),
            value: value.into(),
        }
    }
}

/// An event that occurs during task execution, suitable for JSONL emission.
#[derive(Debug, Clone)]
pub enum EvidenceEvent {
    /// Task started execution.
    TaskStarted {
        timestamp: u64,
    },
    /// Task completed successfully.
    TaskCompleted {
        timestamp: u64,
        duration_ms: u64,
    },
    /// Task failed.
    TaskFailed {
        timestamp: u64,
        duration_ms: u64,
        error: String,
    },
    /// Task was skipped (e.g., cache hit).
    TaskSkipped {
        timestamp: u64,
        reason: String,
    },
    /// Cache hit for this task.
    CacheHit {
        timestamp: u64,
        predicted: bool,
    },
    /// Cache miss for this task.
    CacheMiss {
        timestamp: u64,
        predicted: bool,
    },
    /// General log message.
    Log {
        timestamp: u64,
        level: String,
        message: String,
    },
}

/// Storage interface for persisting task results and pipeline state.
pub trait Storage: Send + Sync {
    /// Save a task result to storage.
    fn save_task_result(&self, task_id: &TaskId, result: &TaskResult);
    /// Load a task result from storage, if present.
    fn load_task_result(&self, task_id: &TaskId) -> Option<TaskResult>;
}

/// Context provided to tasks during execution.
pub struct ExecutionContext {
    pub storage: Box<dyn Storage>,
    pub env: HashMap<String, String>,
    pub working_dir: std::path::PathBuf,
}

impl ExecutionContext {
    pub fn new(storage: Box<dyn Storage>) -> Self {
        Self {
            storage,
            env: HashMap::new(),
            working_dir: std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from(".")),
        }
    }

    /// Save a task result using the internal storage.
    pub fn save_task_result(&self, task_id: &TaskId, result: &TaskResult) {
        self.storage.save_task_result(task_id, result);
    }

    /// Load a task result using the internal storage.
    pub fn load_task_result(&self, task_id: &TaskId) -> Option<TaskResult> {
        self.storage.load_task_result(task_id)
    }

    /// Get an environment variable.
    pub fn get_env(&self, key: &str) -> Option<&str> {
        self.env.get(key).map(|s| s.as_str())
    }

    /// Set an environment variable.
    pub fn set_env(&mut self, key: String, value: String) {
        self.env.insert(key, value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct DummyStorage;

    impl Storage for DummyStorage {
        fn save_task_result(&self, _task_id: &TaskId, _result: &TaskResult) {
            // no-op
        }

        fn load_task_result(&self, _task_id: &TaskId) -> Option<TaskResult> {
            None
        }
    }

    #[test]
    fn test_task_id() {
        let id = TaskId::new("my_pipeline", "build", Some("my_crate".to_string()));
        assert_eq!(id.pipeline, "my_pipeline");
        assert_eq!(id.task, "build");
        assert_eq!(id.crate_name, Some("my_crate".to_string()));
    }

    #[test]
    fn test_task_result() {
        let success = TaskResult::success(vec![], vec![]);
        assert_eq!(success.status, TaskStatus::Success);
        let failure = TaskResult::failure(vec![]);
        assert_eq!(failure.status, TaskStatus::Failure);
        let skipped = TaskResult::skipped(vec![]);
        assert_eq!(skipped.status, TaskStatus::Skipped);
    }

    #[test]
    fn test_execution_context() {
        let storage = Box::new(DummyStorage);
        let mut ctx = ExecutionContext::new(storage);
        assert!(ctx.load_task_result(&TaskId::new("p", "t", None)).is_none());
        ctx.set_env("FOO".to_string(), "bar".to_string());
        assert_eq!(ctx.get_env("FOO"), Some("bar"));
    }
}
